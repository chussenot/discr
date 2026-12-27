/* disc-oracle -- run Disc (Loriciel 1990) under Musashi as a deterministic,
 * headless trace generator.  Hatari stays the reference; this exists to make
 * traces cheap enough for a test suite.
 *
 * The machine it emulates is exactly what reports/oracle-scope.md measured the
 * game to need, and nothing else: 1 MB of RAM, a level-4 VBL at $8198, an IKBD
 * ACIA, MFP Timers A and B, write-only stubs for the PSG, palette and screen
 * base, and the ST's bus timing (the main loop's pace depends on it).  Any other hardware access aborts the run, because an
 * oracle that quietly returns 0 for a register nobody stubbed is worse than no
 * oracle at all.
 *
 * --timing st (default) counts ST cycles.  --timing legacy keeps the CPU time
 * the oracle had before that (Musashi's counts, no Timer B interrupt), under
 * which the committed recordings were made: see oracle/README.md.  Every
 * `legacy` test below is that older behaviour; do not "fix" it.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <openssl/sha.h>
#include "musashi/m68k.h"

#define RAM_SIZE   0x100000u
#define ADDR_MASK  0x00ffffffu
#define VBL_HANDLER 0x8198u
#define STATE_LO   0x0000u
#define STATE_HI   0x8000u
/* PAL: 512 cycles/line * 313 lines at 8 MHz */
#define FRAME_CYCLES_DEFAULT 160256

/* MFP vector base is $100.  ACIA is source 6 -> vector $46 ($118);
 * Timer A is source 13 -> vector $4d ($134). Higher source number wins. */
#define ACIA_VECTOR   0x46
#define TIMERA_VECTOR 0x4d
#define TIMERB_VECTOR 0x48
/* ST timing Musashi does not know, measured against Hatari
 * (reports/main-loop-pacing.md section 7).  Exception entry: the MFP's vector
 * fetch and the VBL autovector's E-clock sync.  Musashi charges a
 * user-vectored (MFP) interrupt 4 cycles. */
#define MFP_EXCEPTION_CYCLES 56
#define VBL_EXCEPTION_CYCLES 56
/* The VBL interrupt is raised at cycle 64 of the frame, so the seed, taken at
 * the handler's first instruction, stands one exception later. */
#define VBL_AT_CYCLE 64
#define SEED_CYCLE (VBL_AT_CYCLE + VBL_EXCEPTION_CYCLES)
/* A 50 Hz frame's picture: 200 lines of 512 cycles from line 63.  Timer B in
 * event-count mode counts each line at the end of its picture. */
#define LINE_CYCLES 512
#define TOP_LINE 63
#define DISPLAY_LINES 200
#define LINE_END_CYCLE 404
#define PICTURE_END_CYCLE 376
/* ST clocks: MFP 2.4576 MHz, CPU 8.021247 MHz (PAL) */
#define MFP_HZ 2457600.0
#define CPU_HZ 8021247.0

static uint8_t ram[RAM_SIZE];
static int permissive = 0, debug_regs = 0;
static long dump_pcs = 0;
static long win_lo = -1, win_hi = -1;
static long frame_cycles = FRAME_CYCLES_DEFAULT;
static double cycles_now = 0;
static int legacy;      /* --timing legacy */
static int shadow;      /* legacy: a Timer B handler is being run on the side */
static long unstubbed = 0;

static uint8_t mfp_tacr, mfp_tbcr, mfp_tadr, mfp_tbdr;

/* ---- interrupt state --------------------------------------------------- */
static int vbl_pending = 0, acia_pending = 0, tima_pending = 0, timb_pending = 0;

static void refresh_irq(void)
{
    m68k_set_irq((tima_pending || timb_pending || acia_pending) ? 6
                 : (vbl_pending ? 4 : 0));
}

/* ---- ST bus timing ------------------------------------------------------
 * The ST's clock is Musashi's cycles plus `st_wait`, what the machine adds.
 * The MMU gives the 68000 the bus every 4 cycles, so an access that would
 * start in between waits 2.  Every instruction is closed when the next one (or
 * an interrupt) begins: its count and its opcode say where its 2-cycle
 * internal steps fall, and each one that would leave the next bus access off a
 * boundary costs 2 more.  One at the end of an instruction is left in `phase`,
 * where an instruction that starts with another takes it up ("pairing"). */
static double st_wait;        /* added so far */
static double raw_mark;       /* Musashi's clock when the open instruction began */
static int phase;             /* 0 or 2: where the open instruction began */
static int open_ir = -1;      /* its opcode */
static int io_wait;           /* wait states its register accesses cost */
static double next_event = 1e300;   /* st_now() at which run_until must act */

static double raw_now(void) { return cycles_now + m68k_cycles_run(); }
/* The ST clock inside m68k_execute(), and between two calls of it. */
static double st_now(void) { return raw_now() + st_wait; }
static double st_idle(void) { return cycles_now + st_wait; }

/* Internal 2-cycle steps before the first bus access (*lead) and between two
 * accesses (*mid, a count).  Whatever is left of `n` mod 4 trails. */
static void idle_steps(unsigned ir, int n, int *lead, int *mid)
{
    unsigned top = ir >> 12, mode = (ir >> 3) & 7, reg = ir & 7;
    int idx = mode == 6 || (mode == 7 && reg == 3);      /* (d8,An|PC,Xn) */
    int ea = idx || mode == 4;                           /* or -(An) */
    *lead = *mid = 0;
    if (top == 6 || (ir & 0xf0f8) == 0x50c8) { *lead = n & 2; return; }
                                                         /* Bcc, BSR, DBcc */
    if ((ir & 0xff80) == 0x4e80) {                       /* JSR, JMP */
        if (idx || mode == 5 || (mode == 7 && reg == 0)) *lead = 2;
        return;
    }
    if ((ir & 0xf1c0) == 0x41c0 || ((ir & 0xffc0) == 0x4840 && mode)) {
        if (idx) { *lead = 2; *mid = 1; }                /* LEA, PEA */
        return;
    }
    if ((ir & 0xfb80) == 0x4880 && mode) { *mid = idx; return; }     /* MOVEM */
    if (top >= 1 && top <= 3) {                          /* MOVE, MOVEA */
        if (ea) *lead = 2;
        if (((ir >> 6) & 7) == 6) { if (mode < 2) *lead = 2; else *mid = 1; }
        return;
    }
    if (!ea) return;
    if (ir >= 0x4e40 && ir <= 0x4e7f) return;            /* TRAP .. MOVEC */
    if (top == 0xe && (ir & 0x00c0) != 0x00c0) return;   /* a register shift */
    if (top == 0 && !(ir & 0x0100)) *mid = 1;            /* #imm comes first */
    else *lead = 2;
}

/* Charge the open instruction, whose count ends now. */
static void st_close(void)
{
    double raw = raw_now();
    if (open_ir >= 0) {
        int n = (int)(raw - raw_mark), lead, mid, wait = 0;
        idle_steps((unsigned)open_ir, n, &lead, &mid);
        if ((phase + lead) & 3) wait = 2;               /* the first access */
        st_wait += wait + 2 * mid + io_wait;
        phase = (n - lead - 2 * mid) & 3;               /* what trails */
    }
    open_ir = -1;
    io_wait = 0;
    raw_mark = raw;
}

/* Interrupt entry.  `charged` is what Musashi adds for it after the
 * acknowledge; the ST takes `real`, from a 4-cycle boundary. */
static void st_exception(int charged, int real)
{
    st_close();
    st_wait += phase + real - charged;
    phase = 0;
}

int disc_int_ack(int level)
{
    if (level == 6) {
        if (!legacy) st_exception(4, MFP_EXCEPTION_CYCLES);
        /* MFP priority is by source number: A (13), B (8), ACIA (6). */
        if (tima_pending) { tima_pending = 0; refresh_irq(); return TIMERA_VECTOR; }
        if (timb_pending) { timb_pending = 0; refresh_irq(); return TIMERB_VECTOR; }
        /* The ACIA does NOT deassert on acknowledge -- it keeps its interrupt
         * up for as long as a byte is waiting in the receive register, and the
         * handler clears it by reading $FFFC02.  Clearing it here instead lost
         * the second byte of every IKBD packet: the decoder is a two-interrupt
         * state machine ($FF, then the joystick state), so $6c58 never
         * updated.  An idle script cannot see this; the input differ found it
         * on the first press. */
        return ACIA_VECTOR;
    }
    if (level == 4) {
        if (!legacy) st_exception(44, VBL_EXCEPTION_CYCLES);
        vbl_pending = 0; refresh_irq(); return M68K_INT_ACK_AUTOVECTOR;
    }
    return M68K_INT_ACK_SPURIOUS;
}

/* ---- MFP Timer A -------------------------------------------------------
 * Phase 0 said both timers were RAM-free below $8000 and could be skipped.
 * That was right about Timer A's steady-state path and wrong about its exit
 * path: when the sample stream hits its terminating 0, $83fe clears $6c5b and
 * $6c5c -- the "sound effect busy" latch that the disc engine sets at $a6c4
 * before pointing USP at the sample and starting the timer.  The differ found
 * it as a 2-byte disagreement.  So Timer A is emulated for real. */
static const int MFP_PRESCALE[8] = {0, 4, 10, 16, 50, 64, 100, 200};
static double tima_deadline = 0;
static double tima_period = 0;

static void tima_reload(void)
{
    int ps = MFP_PRESCALE[mfp_tacr & 7];
    int cnt = mfp_tadr ? mfp_tadr : 256;
    if (!ps) { tima_period = 0; return; }         /* stopped */
    tima_period = (double)ps * cnt * CPU_HZ / MFP_HZ;
    /* legacy: from the start of the running timeslice, as it always was. */
    tima_deadline = (legacy ? cycles_now : st_now()) + tima_period;
}

/* ---- MFP Timer B -------------------------------------------------------
 * The match's VBL handler starts it in event-count mode, to interrupt at
 * display lines 40 and 125, where $8320 and $8362 rewrite the palette.  Only
 * that mode is emulated. */
static double timb_deadline = -1;     /* -1: not counting */
static double frame_origin;           /* st_now() at cycle 0 of frame 0 */

/* The time the `count`-th picture line after `t` ends. */
static double line_event(double t, int count)
{
    double first = frame_origin
        + (double)(long)((t - frame_origin) / frame_cycles) * frame_cycles
        + TOP_LINE * LINE_CYCLES + LINE_END_CYCLE;
    long line = t < first ? 0 : (long)((t - first) / LINE_CYCLES) + 1;
    if (line > DISPLAY_LINES) line = DISPLAY_LINES;
    line += count - 1;
    while (line >= DISPLAY_LINES) { line -= DISPLAY_LINES; first += frame_cycles; }
    return first + (double)line * LINE_CYCLES;
}

static void timb_control(uint8_t v)
{
    int was = mfp_tbcr & 0x0f;
    mfp_tbcr = v;
    if ((v & 0x0f) != 8) { timb_deadline = -1; return; }
    if (was == 8) return;
    timb_deadline = line_event(st_now(), mfp_tbdr ? mfp_tbdr : 256);
    if (timb_deadline < next_event) next_event = timb_deadline;
}

/* ---- frame boundary detection -------------------------------------------
 * The sampling point is "PC == $8198, before that instruction runs", and it
 * cannot be seen from outside m68k_execute(): the interrupt dispatch and the
 * handler's first instruction happen inside a single call, so an external
 * `if (PC == 0x8198)` loop always observes $819c and samples a frame late.
 * (Measured as $6ab4 advancing by 2 per frame.)  Musashi's instruction hook
 * DOES fire before each instruction, so the frame is emitted from in there.
 * m68k_end_timeslice() then hands control back -- it does not stop the
 * current instruction, but by that point we have already sampled. */
#define WATCH_REPORT_MAX 4000

static int sample_armed = 0, sampled = 0;
static long cur_frame = 0;
static FILE *trace_out = NULL;
static void emit_frame(FILE *out, long frame);

/* --callers ADDR reports, every time execution reaches ADDR, the longword on
 * top of the stack -- which for a bsr/jsr is the return address.  It answers
 * "who calls this, and how often" for a routine no static reference points at,
 * which is a routine reached through a pointer or from code the Ghidra import
 * never disassembled.  Those two look identical to `xref`. */
static long callers_at = -1;
static long callers_reported;

/* How many times the game's update pass ($a4ea, the disc loop, which $96be
 * calls once per pass) has run since the last sample.
 *
 * This exists because "one tick == one VBL" is a model of the SAMPLING, not of
 * the update. $96ba-$96cc sits in the MAIN LOOP, not in the VBL handler, and
 * between two samples it may complete 0, 1 or 2 passes depending on what else
 * the frame had to do -- measured: 0 then 2 on alternate frames of the walkleft
 * programme from frame 191, while $6ab4 still advances by exactly 1. */
#define UPDATE_PASS_PC 0xa4eaU
static unsigned updates_since_sample;

/* The two joystick bytes as each pass actually consumed them.
 *
 * $10ec6 bsr $d2cc REWRITES $6da1 and $10ece bsr $abb2 consumes it, both inside
 * the repeat loop -- so with two passes in one sampled frame there are two
 * different AI bytes and the sample only shows the last.  Recorded at $96c6,
 * after the dispatcher has run and while both bytes still hold what that pass
 * used. */
/* The OUTER main-loop iteration, which is not the same thing as a pass.
 *
 * $96cc bpl branches back to $96be, not to $96b6 -- so the four-slot collapse
 * advance at $96b6 (bsr $a4bc, one slot per $10 bytes from $779e) runs ONCE per
 * outer iteration while the disc loop + dispatcher inside run 1..2 times.  And
 * an outer iteration is not once per sample either: measured 237 of them over
 * the 275 frames of walkleft, absent on exactly the frames that carry two
 * passes.  Without this, disc-core steps a collapse 48 times in 48 frames and
 * the ST takes 85.  Part 11h. */
#define OUTER_PC 0x96b6U
static unsigned outer_since_sample;

#define PASS_INPUT_PC 0x96c6U
#define PASS_MAX 4
static unsigned char pass_joy[PASS_MAX], pass_ai[PASS_MAX], pass_joy2[PASS_MAX];
static unsigned pass_n;

/* A joystick report is an interrupt, so it can land while the dispatcher
 * ($96c2 bsr $10eac) is running: the players have read the byte before it and
 * the sample at $96c6 shows the byte after.  For a frame in which that
 * happened, `pass_read` gives [$6c58, $6c59] of each pass as the dispatcher
 * first read them (a port it did not read: its byte at $96c6).  Every other
 * frame has no such key: pass_joy and pass_joy2 are what was read. */
#define DISPATCH_PC 0x96c2U
#define REPORT_LO   0x8370U          /* the ACIA handler, up to Timer A's */
#define REPORT_HI   0x83d2U
static int dispatching, landed;
static int read_byte[2];             /* -1: not read in this dispatch */
static unsigned char pass_read[PASS_MAX][2];

/* --probe PC LO HI appends one NDJSON line to --probe-out every time execution
 * reaches PC, BEFORE that instruction runs: the frame, D0-A7, and RAM [LO, HI).
 *
 * One at a routine's entry and one at the instruction its caller returns to
 * turn that routine into complete input/output pairs, which a per-VBL sample
 * cannot do for anything called from the main loop (0, 1 or 2 passes a frame,
 * and the state a pass READ is never the state a sample shows). */
#define PROBE_MAX 8
static struct { unsigned pc, lo, hi; } probes[PROBE_MAX];
static int probe_n;
static FILE *probe_out;

static void probe_emit(unsigned pc, unsigned lo, unsigned hi)
{
    unsigned a;
    int r;
    /* cyc: the ST clock, from cycle 0 of the seed's frame.  legacy: Musashi's
     * cycles since the seed. */
    fprintf(probe_out, "{\"pc\":%u,\"frame\":%ld,\"cyc\":%.0f,\"regs\":[", pc,
            cur_frame, legacy ? raw_now() : st_now() - frame_origin);
    for (r = 0; r < 16; r++)
        fprintf(probe_out, "%s%u", r ? "," : "",
                m68k_get_reg(NULL, (m68k_register_t)(M68K_REG_D0 + r)));
    fprintf(probe_out, "],\"lo\":%u,\"mem\":\"", lo);
    for (a = lo; a < hi && a < RAM_SIZE; a++) fprintf(probe_out, "%02x", ram[a]);
    fprintf(probe_out, "\"}\n");
}

void disc_instr_hook(unsigned int pc)
{
    int pi;
    if (shadow) return;
    if (!legacy) {
        st_close();
        open_ir = (pc & ADDR_MASK) + 1 < RAM_SIZE
            ? (ram[pc & ADDR_MASK] << 8) | ram[(pc & ADDR_MASK) + 1] : -1;
        if (st_now() >= next_event) m68k_end_timeslice();
    }
    for (pi = 0; pi < probe_n; pi++)
        if ((pc & ADDR_MASK) == probes[pi].pc)
            probe_emit(probes[pi].pc, probes[pi].lo, probes[pi].hi);
    if (callers_at >= 0 && (long)(pc & ADDR_MASK) == callers_at
        && callers_reported++ < WATCH_REPORT_MAX) {
        unsigned sp = m68k_get_reg(NULL, M68K_REG_SP) & ADDR_MASK;
        fprintf(stderr, "caller frame %ld  ret $%06x  (sp $%06x)\n",
                cur_frame, m68k_read_memory_32(sp), sp);
    }
    if ((pc & ADDR_MASK) == UPDATE_PASS_PC) updates_since_sample++;
    if ((pc & ADDR_MASK) == OUTER_PC) outer_since_sample++;
    if ((pc & ADDR_MASK) == DISPATCH_PC) {
        dispatching = 1;
        read_byte[0] = read_byte[1] = -1;
    }
    if ((pc & ADDR_MASK) == PASS_INPUT_PC) dispatching = 0;
    if ((pc & ADDR_MASK) == PASS_INPUT_PC && pass_n < PASS_MAX) {
        int port;
        for (port = 0; port < 2; port++)
            pass_read[pass_n][port] = read_byte[port] >= 0 ? read_byte[port]
                                                          : ram[0x6c58 + port];
        pass_joy[pass_n] = ram[0x6c58];
        pass_ai[pass_n] = ram[0x6da1];
        pass_joy2[pass_n] = ram[0x6c59]; /* player 2 when $6da0 = 0 */
        pass_n++;
    }
    if (sample_armed && (pc & ADDR_MASK) == VBL_HANDLER) {
        emit_frame(trace_out, cur_frame);
        sample_armed = 0;
        sampled = 1;
        m68k_end_timeslice();
    }
}

/* ---- IKBD ACIA --------------------------------------------------------- */
/* The real IKBD only emits a joystick packet when the state CHANGES (measured:
 * holding a direction produced 2 ACIA interrupts, not one per frame), so the
 * queue is fed on transitions only. */
static uint8_t ikbd_q[256];
static int ikbd_head = 0, ikbd_tail = 0;

/* Packets do not arrive on the frame boundary.  The IKBD runs at 7812.5 baud
 * and is not synchronised to the VBL, so a byte lands somewhere inside the
 * frame.  MEASURED (see reports/exploration-report.md):
 *
 *   - ACIA handler entry ($8370) is UNIFORM over the frame: 24 samples spread
 *     evenly from FrameCycles 15960 to 153184.
 *   - The game consumes $6c58 at ~23200 cycles (scanline ~45), found by
 *     bisecting --ikbd-delay against the Hatari reference: agreement steps
 *     from 61 frames to 364 between 23125 and 23312.
 *
 * Arrivals are uniform and the read moves with the load, so no one delay is
 * right: half a frame is the fixed delay least often an iteration apart (about
 * one change in six; reports/main-loop-pacing.md section 8.4). A script line
 * can give a measured arrival instead. */
#define IKBD_DELAY_DEFAULT 80128        /* half a PAL frame, inside the plateau */
static uint8_t stage_q[64];
static int stage_n = 0;
static double stage_at = -1;
static long ikbd_delay = -1;          /* cycles into the frame; <0 = half */

static void ikbd_push(uint8_t b)
{
    int n = (ikbd_tail + 1) & 255;
    if (n == ikbd_head) { fprintf(stderr, "ikbd queue overflow\n"); exit(3); }
    ikbd_q[ikbd_tail] = b;
    ikbd_tail = n;
    acia_pending = 1;          /* RDRF: a byte is waiting */
    refresh_irq();
}

static int ikbd_empty(void) { return ikbd_head == ikbd_tail; }

static uint8_t ikbd_pop(void)
{
    uint8_t b;
    if (ikbd_empty()) return 0;
    b = ikbd_q[ikbd_head];
    ikbd_head = (ikbd_head + 1) & 255;
    acia_pending = !ikbd_empty();   /* still set while more bytes wait */
    refresh_irq();
    return b;
}

/* ---- palette (--palette-out) --------------------------------------------
 * The palette registers are write-only to the game, so a run records them
 * only when asked to: --palette-out FILE writes one line per video frame,
 *
 *   {"frame":N,"colours":[16 words as display line 0 shows them],
 *    "changes":[[line,register,value],...]}
 *
 * A match frame has two more bands than the VBL handler writes: the Timer B
 * handlers at display lines 40 and 125.  Under st timing they are interrupts
 * and the line of a write is where the beam stands on the ST clock.
 *
 * Under legacy timing that interrupt is not delivered (it would move the main
 * loop's timing, and the handlers touch nothing below $8000 that the game
 * reads).  Instead, with the flag, the handler is run on the side at the line
 * it would fire: the CPU is saved, the handler executed until its rte, every
 * RAM byte it wrote put back, the CPU restored.  Only its palette writes and
 * its Timer B reprogramming are kept, and no cycle of it is counted.
 *
 * The registers' value before the first write is taken from the seed: the
 * sixteen words at ($6c4e), the table the last fade ran towards.  */
#define PAL_BASE        0xff8240u
#define TIMERB_VEC_ADDR 0x120u
#define SHADOW_RETURN   0xffff0u
#define PAL_CHANGES_MAX 4096
#define JOURNAL_MAX     4096

static FILE *pal_out;
static int palette_black;       /* --palette-black */
static uint16_t pal_reg[16], pal_start[16];
static struct { short line; uint8_t reg; uint16_t value; }
    pal_changes[PAL_CHANGES_MAX];
static int pal_change_n;
static long pal_frame;
static double pal_vbl_at;               /* cycle at which this frame began */
static int running;                     /* inside m68k_execute */

/* Timer B as the raster sees it; mfp_tbcr/tbdr stay what the program reads. */
static uint8_t raster_cr, raster_dr;
static double raster_at = -1;           /* cycle of the next interrupt */
/* The vector a handler left for the next interrupt; -1: what RAM holds. */
static long raster_vector = -1;

static int shadow_line;
static struct { unsigned a; uint8_t old; } journal[JOURNAL_MAX];
static int journal_n;

static double now_cycles(void)
{
    return cycles_now + (running ? m68k_cycles_run() : 0);
}


/* The display line the beam is on, negative above the picture.  st: the first
 * line a write made now shows on in full or in part, the current one until its
 * picture ends. */
static int beam_line(void)
{
    double t;
    if (legacy) {
        if (shadow) return shadow_line;
        return (int)((now_cycles() - pal_vbl_at) / LINE_CYCLES) - TOP_LINE;
    }
    t = st_now() - frame_origin;
    t -= (double)(long)(t / frame_cycles) * frame_cycles;
    return (int)((t + LINE_CYCLES - PICTURE_END_CYCLE) / LINE_CYCLES) - TOP_LINE;
}

/* A long writes two registers; returns the last one's value. */
static uint16_t pal_store(unsigned int addr, unsigned int val, int size)
{
    int reg = (addr - PAL_BASE) / 2;
    uint16_t v = val;
    if (size == 1)
        v = (addr & 1) ? (pal_reg[reg] & 0xff00) | (val & 0xff)
                       : (pal_reg[reg] & 0x00ff) | ((val & 0xff) << 8);
    return pal_reg[reg] = v;
}

static void pal_write(unsigned int addr, unsigned int val, int size)
{
    int reg = (addr - PAL_BASE) / 2, line = beam_line();
    uint16_t v = pal_store(addr, val, size);
    if (line <= 0) { pal_start[reg] = v; return; }
    if (line >= DISPLAY_LINES) return;          /* shows from the next frame */
    if (pal_change_n == PAL_CHANGES_MAX) {
        fprintf(stderr, "palette: too many changes in frame %ld\n", pal_frame);
        exit(6);
    }
    pal_changes[pal_change_n].line = line;
    pal_changes[pal_change_n].reg = reg;
    pal_changes[pal_change_n].value = v;
    pal_change_n++;
}

/* A write to $fffa1b/$fffa21.  Event count (mode 8) counts display lines. */
static void raster_write(unsigned int addr, unsigned int val)
{
    int line;
    if (addr == 0xfffa21) { raster_dr = val; return; }
    raster_cr = val & 0x0f;
    raster_at = -1;
    if (!shadow) raster_vector = -1;    /* the program sets $120 itself */
    if (raster_cr != 8) return;
    line = beam_line();
    if (line < 0) line = 0;
    line += raster_dr ? raster_dr : 256;
    if (line < DISPLAY_LINES)
        raster_at = pal_vbl_at + (double)(TOP_LINE + line) * LINE_CYCLES;
}

/* Run the Timer B handler at ($120) as the interrupt would, then undo it. */
static void raster_fire(void)
{
    static void *context;
    unsigned int sp;
    long guard = 0;
    int line = (int)((raster_at - pal_vbl_at) / LINE_CYCLES) - TOP_LINE;
    raster_at = -1;
    if (!context) context = malloc(m68k_context_size());
    m68k_get_context(context);
    shadow = 1;
    shadow_line = line;
    journal_n = 0;
    m68k_set_reg(M68K_REG_SR, 0x2700);
    sp = m68k_get_reg(NULL, M68K_REG_SP) - 6;
    m68k_write_memory_16(sp, 0x2700);
    m68k_write_memory_32(sp + 2, SHADOW_RETURN);
    m68k_set_reg(M68K_REG_SP, sp);
    m68k_set_reg(M68K_REG_PC, raster_vector >= 0 ? (unsigned)raster_vector
                              : m68k_read_memory_32(TIMERB_VEC_ADDR));
    do {
        m68k_execute(1);
    } while ((m68k_get_reg(NULL, M68K_REG_PC) & ADDR_MASK) != SHADOW_RETURN
             && ++guard < 100000);
    if (guard >= 100000) {
        fprintf(stderr, "palette: the Timer B handler did not return "
                        "(frame %ld)\n", pal_frame);
        exit(6);
    }
    /* $8320 points $120 at $8362, in the RAM that is about to be put back. */
    raster_vector = m68k_read_memory_32(TIMERB_VEC_ADDR);
    while (journal_n) {
        journal_n--;
        ram[journal[journal_n].a] = journal[journal_n].old;
    }
    shadow = 0;
    m68k_set_context(context);
}

/* Write the frame that has ended and start frame `frame`.  A frame the run
 * did not finish is never written. */
static void pal_next_frame(long frame)
{
    int i;
    if (!pal_out) return;
    fprintf(pal_out, "{\"frame\":%ld,\"colours\":[", pal_frame);
    for (i = 0; i < 16; i++)
        fprintf(pal_out, "%s%u", i ? "," : "", pal_start[i]);
    fprintf(pal_out, "],\"changes\":[");
    for (i = 0; i < pal_change_n; i++)
        fprintf(pal_out, "%s[%d,%d,%u]", i ? "," : "", pal_changes[i].line,
                pal_changes[i].reg, pal_changes[i].value);
    fprintf(pal_out, "]}\n");
    pal_frame = frame;
    pal_vbl_at = cycles_now;
    pal_change_n = 0;
    memcpy(pal_start, pal_reg, sizeof pal_start);
}

static void pal_init(void)
{
    unsigned a = ((unsigned)ram[0x6c4e] << 24) | ((unsigned)ram[0x6c4f] << 16)
               | ((unsigned)ram[0x6c50] << 8) | ram[0x6c51];
    int i;
    if (a + 32 > RAM_SIZE) a = 0x156fc;
    for (i = 0; i < 16; i++)
        pal_reg[i] = pal_start[i] = (ram[a + 2 * i] << 8) | ram[a + 2 * i + 1];
    raster_cr = mfp_tbcr;
    raster_dr = mfp_tbdr;
}

/* ---- hardware stubs ---------------------------------------------------- */

static void io_unstubbed(const char *op, unsigned int addr)
{
    unstubbed++;
    fprintf(stderr, "UNSTUBBED %s $%06x at PC $%06x\n",
            op, addr, m68k_get_reg(NULL, M68K_REG_PPC));
    if (!permissive) {
        fprintf(stderr,
            "aborting: this address is not in the Phase-0 stub list.  Either\n"
            "the game reached code the scope report never exercised, or the\n"
            "list is wrong.  Re-run Phase 0 rather than adding a silent 0.\n");
        exit(4);
    }
}

/* Register accesses: the MFP holds the bus 4 cycles more, the ACIA 6, and
 * the sound chip 4 once an instruction (a movep's bytes included). */
static void io_wait_states(unsigned int addr)
{
    if (legacy) return;
    if (addr >= 0xfffa00 && addr < 0xfffa40) io_wait += 4;
    else if (addr >= 0xfffc00 && addr < 0xfffc08) io_wait += 6;
    else if (addr >= 0xff8800 && addr < 0xff8900 && !io_wait) io_wait = 4;
}

static unsigned int io_read(unsigned int addr, int size)
{
    io_wait_states(addr);
    switch (addr) {
    case 0xfffc00:                       /* IKBD ACIA control/status */
        return (ikbd_empty() ? 0x02 : 0x03) | (ikbd_empty() ? 0 : 0x80);
    case 0xfffc02:                       /* IKBD ACIA data */
        return shadow ? 0 : ikbd_pop();
    case 0xfffa19: return mfp_tacr;
    case 0xfffa1b: return mfp_tbcr;
    case 0xfffa1f: return mfp_tadr;
    case 0xfffa21: return mfp_tbdr;
    default:
        /* The fades ($8250-$82f2) read the registers back: only a run that
         * keeps them can answer. */
        if ((pal_out || !legacy) && addr >= PAL_BASE && addr < PAL_BASE + 32)
            return pal_reg[(addr - PAL_BASE) / 2];
        io_unstubbed(size == 1 ? "read.b" : (size == 2 ? "read.w" : "read.l"), addr);
        return 0;
    }
}

static void io_write(unsigned int addr, unsigned int val, int size)
{
    io_wait_states(addr);
    /* PSG (sound), palette, screen base: write-only, no effect on game state.
     * Timer A/B registers must read back what was written. */
    if (addr >= 0xff8800 && addr <= 0xff8807) return;          /* PSG + mirror */
    if (addr >= 0xff8240 && addr <= 0xff825f) {               /* palette */
        if (pal_out) pal_write(addr, val, size);
        else if (!legacy) pal_store(addr, val, size);
        return;
    }
    if (addr == 0xff8201 || addr == 0xff8203) return;          /* screen base */
    if (legacy && pal_out && (addr == 0xfffa1b || addr == 0xfffa21))
        raster_write(addr, val);
    if (shadow) return;         /* the rest of the machine does not see it */
    switch (addr) {
    case 0xfffa19: {
        int was = mfp_tacr & 7;
        mfp_tacr = val;
        if ((val & 7) && !was) {                    /* start */
            tima_reload();
            /* The running timeslice was sized without it. */
            if (!legacy && tima_period > 0 && tima_deadline < next_event)
                next_event = tima_deadline;
        }
        else if (!(val & 7)) tima_period = 0;      /* stop */
        return;
    }
    case 0xfffa1b:
        if (legacy) mfp_tbcr = val;
        else timb_control(val);
        return;
    case 0xfffa1f: mfp_tadr = val; return;
    case 0xfffa21: mfp_tbdr = val; return;
    default:
        io_unstubbed(size == 1 ? "write.b" : (size == 2 ? "write.w" : "write.l"), addr);
        (void)val;
    }
}

/* ---- memory callbacks --------------------------------------------------
 * RAM is kept as raw big-endian bytes -- the exact layout Hatari's savebin
 * produces -- so a hash of the buffer is comparable to Hatari's by
 * construction, and the byte assembly happens here instead. */
static inline int is_io(unsigned int a) { return a >= 0xff8000u; }

unsigned int m68k_read_memory_8(unsigned int address)
{
    unsigned int a = address & ADDR_MASK;
    if (dispatching && (a == 0x6c58 || a == 0x6c59) && read_byte[a - 0x6c58] < 0)
        read_byte[a - 0x6c58] = ram[a];
    if (a < RAM_SIZE) return ram[a];
    if (is_io(a)) return io_read(a, 1);
    io_unstubbed("read.b", a);
    return 0;
}

unsigned int m68k_read_memory_16(unsigned int address)
{
    unsigned int a = address & ADDR_MASK;
    if (a + 1 < RAM_SIZE) return ((unsigned)ram[a] << 8) | ram[a + 1];
    if (is_io(a)) return io_read(a, 2);
    io_unstubbed("read.w", a);
    return 0;
}

unsigned int m68k_read_memory_32(unsigned int address)
{
    unsigned int a = address & ADDR_MASK;
    if (a + 3 < RAM_SIZE)
        return ((unsigned)ram[a] << 24) | ((unsigned)ram[a + 1] << 16) |
               ((unsigned)ram[a + 2] << 8) | ram[a + 3];
    if (is_io(a)) return (io_read(a, 2) << 16) | io_read(a + 2, 2);
    io_unstubbed("read.l", a);
    return 0;
}

/* ---- write watch ------------------------------------------------------- */
/* --watch LO HI reports every write that lands in [LO, HI) together with the PC
 * that made it and the frame it happened on.  It exists because "who writes
 * this address" is the question this project asks most often, and answering it
 * in Hatari costs a debugger session per attempt.  Writes are reported as they
 * happen, so a single run answers it for every address in the range at once. */
static long watch_lo = -1, watch_hi = -1;
static long disasm_at = -1;
static int disasm_n;
static long watch_reported;

static void shadow_keep(unsigned int a, int width)
{
    int i;
    for (i = 0; i < width; i++) {
        if (journal_n == JOURNAL_MAX) {
            fprintf(stderr, "palette: the Timer B handler wrote too much\n");
            exit(6);
        }
        journal[journal_n].a = a + i;
        journal[journal_n++].old = ram[a + i];
    }
}

static void watch_write(unsigned int a, unsigned int value, int width)
{
    if (shadow) { if (a + width <= RAM_SIZE) shadow_keep(a, width); return; }
    if (watch_lo < 0 || (long)a + width <= watch_lo || (long)a >= watch_hi) return;
    if (watch_reported == WATCH_REPORT_MAX) {
        /* Say so rather than truncating in silence: a measurement tool that
         * stops reporting without telling you is worse than one that refuses. */
        fprintf(stderr, "watch: report cap %d reached at frame %ld -- narrow the "
                        "range or raise WATCH_REPORT_MAX\n",
                WATCH_REPORT_MAX, cur_frame);
    }
    if (watch_reported++ >= WATCH_REPORT_MAX) return;
    fprintf(stderr, "watch frame %ld  pc $%06x  write.%c $%06x = $%0*x\n",
            cur_frame, m68k_get_reg(NULL, M68K_REG_PPC),
            width == 1 ? 'b' : width == 2 ? 'w' : 'l', a, width * 2, value);
}

void m68k_write_memory_8(unsigned int address, unsigned int value)
{
    unsigned int a = address & ADDR_MASK;
    watch_write(a, value, 1);
    if (dispatching && (a == 0x6c58 || a == 0x6c59)) {
        unsigned pc = m68k_get_reg(NULL, M68K_REG_PPC) & ADDR_MASK;
        if (pc >= REPORT_LO && pc < REPORT_HI) landed = 1;
    }
    if (a < RAM_SIZE) { ram[a] = value & 0xff; return; }
    if (is_io(a)) { io_write(a, value & 0xff, 1); return; }
    io_unstubbed("write.b", a);
}

void m68k_write_memory_16(unsigned int address, unsigned int value)
{
    unsigned int a = address & ADDR_MASK;
    watch_write(a, value, 2);
    if (a + 1 < RAM_SIZE) { ram[a] = (value >> 8) & 0xff; ram[a + 1] = value & 0xff; return; }
    if (is_io(a)) { io_write(a, value & 0xffff, 2); return; }
    io_unstubbed("write.w", a);
}

void m68k_write_memory_32(unsigned int address, unsigned int value)
{
    unsigned int a = address & ADDR_MASK;
    watch_write(a, value, 4);
    if (a + 3 < RAM_SIZE) {
        ram[a] = (value >> 24) & 0xff; ram[a + 1] = (value >> 16) & 0xff;
        ram[a + 2] = (value >> 8) & 0xff; ram[a + 3] = value & 0xff;
        return;
    }
    if (is_io(a)) { io_write(a, value >> 16, 2); io_write(a + 2, value & 0xffff, 2); return; }
    io_unstubbed("write.l", a);
}

/* Musashi asks for these when disassembling / for immediate reads. */
unsigned int m68k_read_disassembler_16(unsigned int a) { return m68k_read_memory_16(a); }
unsigned int m68k_read_disassembler_32(unsigned int a) { return m68k_read_memory_32(a); }

/* --timing legacy: run n CPU cycles, breaking the run so Timer A fires on
 * schedule. */
static void run_cycles(double n)
{
    while (n > 0) {
        int chunk = (int)(n > 100000 ? 100000 : n), got;
        if (stage_at >= 0) {
            double d = stage_at - cycles_now;
            if (d < 1) d = 1;
            if (d < chunk) chunk = (int)d;
        }
        if (tima_period > 0) {
            double d = tima_deadline - cycles_now;
            if (d < 1) d = 1;
            if (d < chunk) chunk = (int)d;
        }
        if (raster_at >= 0) {
            double d = raster_at - cycles_now;
            if (d < 1) d = 1;
            if (d < chunk) chunk = (int)d;
        }
        if (chunk < 1) chunk = 1;
        running = 1;
        got = m68k_execute(chunk);
        running = 0;
        cycles_now += got;
        n -= got;
        if (stage_at >= 0 && cycles_now >= stage_at) {
            int k;
            for (k = 0; k < stage_n; k++) ikbd_push(stage_q[k]);
            stage_n = 0; stage_at = -1;
        }
        if (tima_period > 0 && cycles_now >= tima_deadline) {
            tima_pending = 1;
            refresh_irq();
            tima_deadline += tima_period;
            if (tima_deadline < cycles_now) tima_deadline = cycles_now + tima_period;
        }
        if (raster_at >= 0 && cycles_now >= raster_at) raster_fire();
    }
}

/* Run to time `end` on the ST clock, raising what falls due on the way; with
 * `until_sample`, stop at the VBL handler's entry instead.  The instruction
 * hook ends a timeslice at next_event, since a slice's length in Musashi
 * cycles does not say how long it takes. */
static void run_until(double end, int until_sample)
{
    long guard = 0;
    for (;;) {
        double t = st_idle(), next = end, d;
        int chunk;
        if (stage_at >= 0 && t >= stage_at) {
            int k;
            for (k = 0; k < stage_n; k++) ikbd_push(stage_q[k]);
            stage_n = 0; stage_at = -1;
        }
        if (tima_period > 0 && t >= tima_deadline) {
            tima_pending = 1;
            refresh_irq();
            tima_deadline += tima_period;
            if (tima_deadline < t) tima_deadline = t + tima_period;
        }
        if (timb_deadline >= 0 && t >= timb_deadline) {
            timb_pending = 1;
            refresh_irq();
            timb_deadline = line_event(timb_deadline, mfp_tbdr ? mfp_tbdr : 256);
        }
        if (until_sample ? sampled || guard++ >= 100000 : t >= end) return;
        if (stage_at >= 0 && stage_at < next) next = stage_at;
        if (tima_period > 0 && tima_deadline < next) next = tima_deadline;
        if (timb_deadline >= 0 && timb_deadline < next) next = timb_deadline;
        next_event = next;
        d = next - t;
        chunk = d > 100000 ? 100000 : d < 1 ? 1 : (int)d;
        if (until_sample && chunk > 200) chunk = 200;
        cycles_now += m68k_execute(chunk);
    }
}

/* ---- seed loading ------------------------------------------------------ */
/* A deliberately small scanner over our own JSON: find "KEY" then the next
 * integer.  Not a general parser -- the file is written by collect.py. */
static long json_int(const char *buf, const char *key, int *found)
{
    char pat[64];
    const char *p;
    snprintf(pat, sizeof pat, "\"%s\"", key);
    p = strstr(buf, pat);
    *found = 0;
    if (!p) return 0;
    p += strlen(pat);
    while (*p && *p != ':') p++;
    if (!*p) return 0;
    p++;
    while (*p == ' ' || *p == '\t' || *p == '\n') p++;
    *found = 1;
    return strtol(p, NULL, 0);
}

static char *slurp(const char *path, long *len)
{
    FILE *f = fopen(path, "rb");
    char *b;
    if (!f) { perror(path); exit(2); }
    fseek(f, 0, SEEK_END); *len = ftell(f); fseek(f, 0, SEEK_SET);
    b = malloc(*len + 1);
    if (fread(b, 1, *len, f) != (size_t)*len) { perror(path); exit(2); }
    b[*len] = 0;
    fclose(f);
    return b;
}

static void hexdigest(const uint8_t *p, size_t n, char out[65])
{
    unsigned char d[SHA256_DIGEST_LENGTH];
    int i;
    SHA256(p, n, d);
    for (i = 0; i < SHA256_DIGEST_LENGTH; i++) sprintf(out + i * 2, "%02x", d[i]);
    out[64] = 0;
}

/* ---- input script ------------------------------------------------------
 *   j <frame> <joy1hex> <joy0hex> [<cycle>]   joystick state of <frame>
 *   k <frame> <scancode> <0|1> [<cycle>]      key break(0)/make(1)
 * <cycle> (decimal) is when in that frame the frame's packets arrive, counted
 * like --ikbd-delay, which stands for it when absent: a measured Hatari
 * arrival (reports/main-loop-pacing.md section 8).  The last one of a frame
 * wins.  Lines starting with '#' are comments. */
struct ev { long frame; int kind, a, b; long at; };
static struct ev *evs; static int nev;

static void load_script(const char *path)
{
    long len; char *buf, *line, *save;
    int cap = 64;
    if (!path) return;
    buf = slurp(path, &len);
    evs = malloc(cap * sizeof *evs);
    for (line = strtok_r(buf, "\n", &save); line; line = strtok_r(NULL, "\n", &save)) {
        long fr, at = -1; int x, y; char k;
        while (*line == ' ') line++;
        if (*line == '#' || !*line) continue;
        if (sscanf(line, "%c %ld %x %x %ld", &k, &fr, &x, &y, &at) < 4) {
            fprintf(stderr, "bad script line: %s\n", line); exit(2);
        }
        if (nev == cap) { cap *= 2; evs = realloc(evs, cap * sizeof *evs); }
        evs[nev].frame = fr; evs[nev].kind = k; evs[nev].a = x; evs[nev].b = y;
        evs[nev].at = at;
        nev++;
    }
    free(buf);
}

static int joy1_state = 0, joy0_state = 0;

/* ---- autopilot ----------------------------------------------------------
 * The oracle is deterministic and runs at ~2500 fps, so it can close the loop
 * on itself: read the game's own state each frame and synthesize the IKBD
 * packets that steer the player, instead of guessing a script blind.
 *
 * The servo needs no knowledge of the disc's coordinate space.  $6cb0 is the
 * player's grid cell (8 + column + 4 if far row, verified in Part 5), so
 * "walk to cell N" is just: cell too high -> Left, too low -> Right.  Whatever
 * it finds is written out as a plain script, because the differ has to replay
 * the exact sequence through Hatari, which cannot run an autopilot. */
static int ap_on = 0, ap_cell = 0, ap_fire_period = 0, ap_fire_from = 0;
static FILE *ap_script = NULL;
static int ap_last_joy = -1;

static void stage_push(uint8_t b)
{
    if (stage_n < (int)sizeof stage_q) stage_q[stage_n++] = b;
}

/* Decide this frame's joystick state from the game's own memory. */
static int autopilot_joy(long frame)
{
    int cell = (ram[0x6cb0] << 8) | ram[0x6cb1];
    int joy = 0;
    if (ap_cell) {
        if (cell > ap_cell) joy = 0x04;          /* Left  */
        else if (cell < ap_cell) joy = 0x08;     /* Right */
    }
    if (ap_fire_period && frame >= ap_fire_from &&
        ((frame - ap_fire_from) % ap_fire_period) < 2)
        joy |= 0x80;
    return joy;
}

static void apply_events(long frame)
{
    int i;
    long at = ikbd_delay >= 0 ? ikbd_delay : IKBD_DELAY_DEFAULT;
    stage_n = 0;
    if (ap_on) {
        int joy = autopilot_joy(frame);
        if (joy != joy1_state) {
            joy1_state = joy;
            stage_push(0xff); stage_push(joy);
            if (ap_script) fprintf(ap_script, "j %ld %02x 00\n", frame, joy);
            ap_last_joy = joy;
        }
        stage_at = stage_n ? st_idle() + (ikbd_delay >= 0 ? ikbd_delay
                                           : IKBD_DELAY_DEFAULT) : -1;
        return;
    }
    for (i = 0; i < nev; i++) {
        if (evs[i].frame != frame) continue;
        if (evs[i].at >= 0) at = evs[i].at;
        if (evs[i].kind == 'j') {
            if (evs[i].a != joy1_state) { joy1_state = evs[i].a; stage_push(0xff); stage_push(joy1_state); }
            if (evs[i].b != joy0_state) { joy0_state = evs[i].b; stage_push(0xfe); stage_push(joy0_state); }
        } else if (evs[i].kind == 'k') {
            stage_push(evs[i].b ? (evs[i].a & 0x7f) : (evs[i].a | 0x80));
        }
    }
    stage_at = stage_n ? st_idle() + at : -1;
}

/* ---- state emission ---------------------------------------------------- */
static unsigned rd16(unsigned a) { return ((unsigned)ram[a] << 8) | ram[a + 1]; }
static unsigned rd32(unsigned a)
{
    return ((unsigned)ram[a] << 24) | ((unsigned)ram[a + 1] << 16) |
           ((unsigned)ram[a + 2] << 8) | ram[a + 3];
}

static void emit_frame(FILE *out, long frame)
{
    char h[65];
    int i;
    hexdigest(ram + STATE_LO, STATE_HI - STATE_LO, h);
    /* $6c59 is player 2's joystick byte; $6da1 is the byte the one-player AI
     * ($d2cc) synthesises in its place, and $6da0 selects between them
     * ($10eac).  $6d9a is the active bonus code.  Part 10. */
    fprintf(out, "{\"frame\":%ld,\"vbl_6ab4\":%u,\"joy_6c58\":%u"
                 ",\"joy_6c59\":%u,\"ai_6da1\":%u,\"mode_6da0\":%u,\"bonus_6d9a\":%d"
                 ",\"repeat_6ab8\":%u,\"updates\":%u,\"outer\":%u"
                 /* discr-b6x (reports/part12-walls.md): the shared PRNG byte
                  * every reader/writer above $d2cc's own roll, the bonus
                  * placer/mint, and the mode/tournament-select rolls all
                  * accumulate into.  $6ab5 (its stride) is already the low
                  * byte of vbl_6ab4 above -- not re-emitted.  $6da6/$6daa are
                  * the AI dispatch's OWN latch (identity fn ptr, priority):
                  * sampling them directly turns "which of the 20 rows is
                  * active" from something a model would have to infer back
                  * into something a fixture states outright.  $6e3a/$6e3c
                  * are the bonus mint's payload and its 20-tick reload gate
                  * (reports/part12-bonus.md, part12-z8m.md); together they
                  * let a script compute forward, from a fixture's own frame
                  * 0, exactly which future gate-fire mints a given code. */
                 ",\"rng_6c5d\":%u,\"latch_id\":%u,\"latch_prio\":%u"
                 ",\"mint_6e3a\":%d,\"gate_6e3c\":%u,\"code_6d9e\":%d,\"code_6d9c\":%d",
            frame, rd16(0x6ab4), ram[0x6c58],
            ram[0x6c59], ram[0x6da1], ram[0x6da0], (int16_t)rd16(0x6d9a),
            /* $6ab8: the main loop at $96ba pushes this and repeats the disc
             * loop + the player dispatcher until it goes negative, so a frame
             * is $6ab8 + 1 updates.  Zero on every frame of both clean
             * fixtures; 1 on the double-step frames of p1_walk. */
            rd16(0x6ab8), updates_since_sample, outer_since_sample,
            ram[0x6c5d], rd32(0x6da6), rd16(0x6daa),
            (int16_t)rd16(0x6e3a), rd16(0x6e3c),
            /* $6d9e/$6d9c: the $9aa2 table's payload/duration for whichever
             * code is active (docs/disc-notes.md's Part 10 table) -- code 1's
             * own "consumable count" (5, no timer), so this is the direct
             * ground truth for whether a hit under $6d9a==1 consumed a use,
             * the same signal reports/part12-z8m.md read for code 3. */
            (int16_t)rd16(0x6d9e), (int16_t)rd16(0x6d9c));
    {   /* one entry per update pass, in order */
        unsigned k;
        fprintf(out, ",\"pass_joy2\":[");
        for (k = 0; k < pass_n; k++) fprintf(out, "%s%u", k ? "," : "", pass_joy2[k]);
        fprintf(out, "]");
        fprintf(out, ",\"pass_joy\":[");
        for (k = 0; k < pass_n; k++) fprintf(out, "%s%u", k ? "," : "", pass_joy[k]);
        fprintf(out, "],\"pass_ai\":[");
        for (k = 0; k < pass_n; k++) fprintf(out, "%s%u", k ? "," : "", pass_ai[k]);
        fprintf(out, "]");
        if (landed) {
            fprintf(out, ",\"pass_read\":[");
            for (k = 0; k < pass_n; k++)
                fprintf(out, "%s[%u,%u]", k ? "," : "", pass_read[k][0],
                        pass_read[k][1]);
            fprintf(out, "]");
        }
    }
    /* Match record.  $6ca0 is the mode byte and $6c60 the opponent; the two
     * scores are each a tens byte and a ones byte ($9938/$9956), kept here as
     * the raw word; $6d14 counts player 1's points in binary.  The clock is
     * four decimal digits $6c7c-$6c7f (mm:ss) plus the VBL divider $6c81,
     * run flag $6c80 and time-up flag $6c82.  $6c83 counts finished end
     * sequences.  end_flags is +$0b, +$0c, +$0d of each player ($6cab..,
     * $6d2b..).  $6c4a is set for as long as the match loop owns the game. */
    fprintf(out, ",\"mode_6ca0\":%u,\"opp_6c60\":%u,\"score\":[%u,%u],\"points_6d14\":%u"
                 ",\"clock\":[%u,%u,%u,%u],\"clock_sub\":%u,\"clock_run\":%u"
                 ",\"time_up\":%u,\"finished\":%u,\"end_flags\":[[%u,%u,%u],[%u,%u,%u]]"
                 ",\"in_match\":%u,\"key_6c56\":%u,\"pause_6c57\":%u",
            ram[0x6ca0], rd16(0x6c60), rd16(0x6d12), rd16(0x6d92), rd16(0x6d14),
            ram[0x6c7c], ram[0x6c7d], ram[0x6c7e], ram[0x6c7f], ram[0x6c81], ram[0x6c80],
            ram[0x6c82], ram[0x6c83], ram[0x6cab], ram[0x6cac], ram[0x6cad],
            ram[0x6d2b], ram[0x6d2c], ram[0x6d2d], ram[0x6c4a], ram[0x6c56], ram[0x6c57]);
    fprintf(out, ",\"player\":[");
    for (i = 0; i < 2; i++) {
        unsigned b = 0x6ca0 + i * 0x80;
        /* Part 10b: +$3a is the animation sequence cursor ($6cda / $6d5a),
         * which the serve gates on ($c06e compares it with $4602); +$6e is the
         * player's throw dir_kind, copied into disc+$0a; +$70 its magnitude,
         * copied into disc+$16 at $a9cc. */
        fprintf(out, "%s{\"x\":%u,\"y\":%u,\"facing\":%u,\"state\":%u,\"cell\":%u"
                     ",\"anim\":%u,\"throw_dk\":%d,\"throw_mag\":%d"
                     ",\"box\":[%d,%d,%d,%d],\"energy\":%d,\"reach\":%d"
                     ",\"discs_out\":%d,\"disc_cap\":%d,\"x_delta\":%d}",
                i ? "," : "", rd16(b + 2), rd16(b + 6), ram[b + 9], ram[b + 0x0e], rd16(b + 0x10),
                (rd16(b + 0x3a) << 16) | rd16(b + 0x3c),
                (int16_t)rd16(b + 0x6e), (int16_t)rd16(b + 0x70),
                /* +$1c..+$22 are the player's hit box, copied out of the current
                 * animation cell's frame block every frame by $f1ca, and read
                 * by the hit test at $110fc-$1112c.  +$76 is the energy the
                 * strike subtracts from at $11178. */
                (int16_t)rd16(b + 0x1c), (int16_t)rd16(b + 0x1e),
                (int16_t)rd16(b + 0x20), (int16_t)rd16(b + 0x22),
                /* The two energies are NOT at the same offset: $11178 docks
                 * player 1's at +$76 and $c9b0 docks player 2's at +$74. The
                 * records are otherwise mirrored, so this one asymmetry is a
                 * trap -- emitting +$76 for both reported player 2's as a
                 * constant 0 for four parts. */
                (int16_t)rd16(b + (i == 0 ? 0x76 : 0x74)),
                /* +$12 is the depth this player can reach a disc from, read by
                 * both hit tests ($11 is p1's $6cb2 = 12, p2's $6d32 = 26).
                 * Nothing in the analysed image writes it. */
                (int16_t)rd16(b + 0x12), (int16_t)rd16(b + 0x6a),
                (int16_t)rd16(b + 0x6c),
                /* +$1a is a per-frame X delta copied out of the animation cell
                 * by $f1ca and consumed by the idle path at $f118 / $abc6. */
                (int16_t)rd16(b + 0x1a));
    }
    fprintf(out, "],\"disc\":[");
    for (i = 0; i < 8; i++) {
        unsigned b = 0x6e3e + i * 0x42;
        /* "flag" is the UNSIGNED +$0a and predates Part 10; "dk" is the same
         * word read signed, which is what it is.  +$08/$10/$11/$12/$16 were
         * added once $a4ea was disassembled: vel_y is integrated at $a556,
         * +$10 is the active byte tested at $a4f0, +$11 the owner tested at
         * $a55e, +$12 the per-disc hook called at $a54c and cleared on every
         * bounce, +$16 the damage subtracted at $a31c. */
        fprintf(out, "%s{\"wx\":%d,\"wy\":%d,\"wz\":%d,\"vx\":%d,\"vy\":%d,\"flag\":%u"
                     ",\"dk\":%d,\"act\":%u,\"own\":%u,\"hook\":%u,\"dmg\":%d"
                     ",\"sx\":%d,\"sy\":%d}",
                i ? "," : "", (int16_t)rd16(b), (int16_t)rd16(b + 2), (int16_t)rd16(b + 4),
                (int16_t)rd16(b + 6), (int16_t)rd16(b + 8), rd16(b + 0x0a),
                (int16_t)rd16(b + 0x0a), ram[b + 0x10], ram[b + 0x11],
                (rd16(b + 0x12) << 16) | rd16(b + 0x14), (int16_t)rd16(b + 0x16),
                (int16_t)rd16(b + 0x0c), (int16_t)rd16(b + 0x0e));
    }
    /* A tile bank is 17 entries of stride 8: 0 unused, 1..8 hit points, 9..16
     * walk copies.  "grid" is the near bank, $7616..$769d.  Its entry 0 is the
     * far bank's entry 16 (the same words). */
    fprintf(out, "],\"grid\":[");
    for (i = 0; i < 17; i++) {
        unsigned b = 0x7616 + i * 8;
        fprintf(out, "%s[%u,%u]", i ? "," : "", rd16(b), rd16(b + 2));
    }
    /* Both banks from $7596, the shared entry once: far 0..16, then near
     * 1..16.  $7596 is the bank player 2's code and $9f5e index; $7616 is
     * player 1's and $a24c's. */
    fprintf(out, "],\"banks\":[");
    for (i = 0; i < 33; i++) {
        unsigned b = 0x7596 + i * 8;
        fprintf(out, "%s[%u,%u]", i ? "," : "", rd16(b), rd16(b + 2));
    }
    /* The object the bonus gate has out.  $6e17 is the barrier's state ($ff
     * out, then the removal draws left); $6e36 is its x, or the bonus tile's
     * position; $6e38 the gate calls either has left.  $6e16, the tile's
     * state, shows in the marks of "banks". */
    fprintf(out, "],\"barrier_6e17\":%u,\"pos_6e36\":%u,\"life_6e38\":%u"
                 ",\"state_sha256\":\"%s\"",
            ram[0x6e17], rd16(0x6e36), rd16(0x6e38), h);
    updates_since_sample = 0;
    outer_since_sample = 0;
    pass_n = 0;
    landed = 0;
    if (win_lo >= 0) {
        long a;
        fprintf(out, ",\"win_lo\":%ld,\"mem\":\"", win_lo);
        for (a = win_lo; a < win_hi && a < (long)RAM_SIZE; a++)
            fprintf(out, "%02x", ram[a]);
        fprintf(out, "\"");
    }
    if (debug_regs)
        fprintf(out, ",\"pc\":%u,\"sr\":%u,\"usp\":%u",
                m68k_get_reg(NULL, M68K_REG_PC), m68k_get_reg(NULL, M68K_REG_SR),
                m68k_get_reg(NULL, M68K_REG_USP));
    fprintf(out, "}\n");
}

/* ---- calling one routine ------------------------------------------------
 * --call ADDR IN OUT runs the routine at ADDR once per state in IN, each time
 * from the pristine seed image with that state written over the --call-window
 * ranges, interrupts masked, until it returns.  IN is the windows' bytes, back
 * to back; OUT is the same layout read back afterwards, plus one status byte
 * (0 returned, 1 still running after CALL_CYCLES).
 *
 * It exists to reach branches play does not: a trace only shows the states the
 * game wandered into. */
#define CALL_CYCLES 2000000
#define CALL_RETURN 0xffff0u           /* a bra.s to itself, up in free RAM */
static struct { unsigned lo, hi; } call_win[4];
static int call_win_n;

static int run_calls(unsigned addr, const char *in, const char *outp)
{
    FILE *f = fopen(in, "rb"), *o = fopen(outp, "wb");
    uint8_t *base = malloc(RAM_SIZE);
    unsigned sp = m68k_get_reg(NULL, M68K_REG_ISP) & ADDR_MASK;
    long n = 0, late = 0;
    if (!f || !o || !base || !call_win_n) {
        fprintf(stderr, "--call needs readable IN, writable OUT and a --call-window\n");
        return 2;
    }
    ram[CALL_RETURN] = 0x60; ram[CALL_RETURN + 1] = 0xfe;
    sp -= 4;
    ram[sp] = 0; ram[sp + 1] = CALL_RETURN >> 16;
    ram[sp + 2] = (uint8_t)(CALL_RETURN >> 8); ram[sp + 3] = (uint8_t)CALL_RETURN;
    memcpy(base, ram, RAM_SIZE);
    for (;;) {
        long used = 0;
        int i, got = 1;
        memcpy(ram, base, RAM_SIZE);
        for (i = 0; i < call_win_n; i++) {
            size_t want = call_win[i].hi - call_win[i].lo;
            if (fread(ram + call_win[i].lo, 1, want, f) != want) got = 0;
        }
        if (!got) break;
        m68k_set_reg(M68K_REG_SR, 0x2700);
        m68k_set_reg(M68K_REG_A7, sp);
        m68k_set_reg(M68K_REG_PC, addr);
        next_event = 1e300;
        while ((m68k_get_reg(NULL, M68K_REG_PC) & ADDR_MASK) != CALL_RETURN
               && used < CALL_CYCLES)
            used += m68k_execute(200);
        for (i = 0; i < call_win_n; i++)
            fwrite(ram + call_win[i].lo, 1, call_win[i].hi - call_win[i].lo, o);
        fputc(used >= CALL_CYCLES, o);
        late += used >= CALL_CYCLES;
        n++;
    }
    fclose(f); fclose(o); free(base);
    fprintf(stderr, "%ld calls, %ld did not return\n", n, late);
    return 0;
}

/* ---- main -------------------------------------------------------------- */
static const struct { const char *n; m68k_register_t r; } REGS[] = {
    {"D0",M68K_REG_D0},{"D1",M68K_REG_D1},{"D2",M68K_REG_D2},{"D3",M68K_REG_D3},
    {"D4",M68K_REG_D4},{"D5",M68K_REG_D5},{"D6",M68K_REG_D6},{"D7",M68K_REG_D7},
    {"A0",M68K_REG_A0},{"A1",M68K_REG_A1},{"A2",M68K_REG_A2},{"A3",M68K_REG_A3},
    {"A4",M68K_REG_A4},{"A5",M68K_REG_A5},{"A6",M68K_REG_A6},{"A7",M68K_REG_A7},
};

int main(int argc, char **argv)
{
    const char *seed = NULL, *script = NULL, *tracef = NULL;
    const char *call_in = NULL, *call_out = NULL;
    long frames = 100, frame, call_at = -1;
    long len; char *js, digest[65];
    FILE *out;
    int i, found, sha_ok;
    unsigned int sr;

    for (i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "--callers") && i + 1 < argc) {
            callers_at = strtol(argv[i + 1], NULL, 0);
            i += 1;
        }
        else if (!strcmp(argv[i], "--disasm") && i + 2 < argc) {
            disasm_at = strtol(argv[i + 1], NULL, 0);
            disasm_n = (int)strtol(argv[i + 2], NULL, 0);
            i += 2;
        }
        else if (!strcmp(argv[i], "--watch") && i + 2 < argc) {
            watch_lo = strtol(argv[i + 1], NULL, 0);
            watch_hi = strtol(argv[i + 2], NULL, 0);
            i += 2;
        }
        else if (!strcmp(argv[i], "--probe") && i + 3 < argc) {
            if (probe_n == PROBE_MAX) { fprintf(stderr, "too many --probe\n"); return 2; }
            probes[probe_n].pc = (unsigned)strtol(argv[++i], NULL, 0);
            probes[probe_n].lo = (unsigned)strtol(argv[++i], NULL, 0);
            probes[probe_n].hi = (unsigned)strtol(argv[++i], NULL, 0);
            probe_n++;
        }
        else if (!strcmp(argv[i], "--call") && i + 3 < argc) {
            call_at = strtol(argv[++i], NULL, 0);
            call_in = argv[++i];
            call_out = argv[++i];
        }
        else if (!strcmp(argv[i], "--call-window") && i + 2 < argc) {
            long lo = strtol(argv[++i], NULL, 0), hi = strtol(argv[++i], NULL, 0);
            if (call_win_n == 4 || lo < 0 || hi <= lo || hi > (long)RAM_SIZE) {
                fprintf(stderr, "bad --call-window\n"); return 2;
            }
            call_win[call_win_n].lo = (unsigned)lo;
            call_win[call_win_n++].hi = (unsigned)hi;
        }
        else if (!strcmp(argv[i], "--palette-out") && i + 1 < argc) {
            pal_out = fopen(argv[++i], "w");
            if (!pal_out) { perror("--palette-out"); return 2; }
        }
        else if (!strcmp(argv[i], "--probe-out") && i + 1 < argc) {
            probe_out = fopen(argv[++i], "w");
            if (!probe_out) { perror("--probe-out"); return 2; }
        }
        else if (!strcmp(argv[i], "--seed") && i + 1 < argc) seed = argv[++i];
        else if (!strcmp(argv[i], "--script") && i + 1 < argc) script = argv[++i];
        else if (!strcmp(argv[i], "--frames") && i + 1 < argc) frames = atol(argv[++i]);
        else if (!strcmp(argv[i], "--trace") && i + 1 < argc) tracef = argv[++i];
        else if (!strcmp(argv[i], "--frame-cycles") && i + 1 < argc) frame_cycles = atol(argv[++i]);
        else if (!strcmp(argv[i], "--timing") && i + 1 < argc) {
            const char *t = argv[++i];
            if (strcmp(t, "st") && strcmp(t, "legacy")) {
                fprintf(stderr, "--timing takes st or legacy, not %s\n", t);
                return 2;
            }
            legacy = !strcmp(t, "legacy");
        }
        else if (!strcmp(argv[i], "--ikbd-delay") && i + 1 < argc) ikbd_delay = atol(argv[++i]);
        else if (!strcmp(argv[i], "--autopilot") && i + 3 < argc) {
            ap_on = 1;
            ap_cell = atoi(argv[++i]);
            ap_fire_period = atoi(argv[++i]);
            ap_fire_from = atoi(argv[++i]);
        }
        else if (!strcmp(argv[i], "--emit-script") && i + 1 < argc) {
            ap_script = fopen(argv[++i], "w");
            if (!ap_script) { perror("--emit-script"); return 2; }
            fprintf(ap_script, "# generated by --autopilot\nj 0 00 00\n");
        }
        else if (!strcmp(argv[i], "--permissive")) permissive = 1;
        else if (!strcmp(argv[i], "--palette-black")) palette_black = 1;
        else if (!strcmp(argv[i], "--debug-regs")) debug_regs = 1;
        else if (!strcmp(argv[i], "--dump-pcs") && i + 1 < argc) dump_pcs = atol(argv[++i]);
        else if (!strcmp(argv[i], "--window") && i + 2 < argc) {
            win_lo = strtol(argv[++i], NULL, 0); win_hi = strtol(argv[++i], NULL, 0);
        }
        else { fprintf(stderr,
            "usage: %s --seed <f.seed> [--script <f>] [--frames N]\n"
            "          [--trace <out.ndjson>] [--window LO HI] [--watch LO HI]\n"
            "          [--disasm ADDR N] [--callers ADDR]\n"
            "          [--call ADDR IN OUT --call-window LO HI]...\n"
            "          [--probe PC LO HI]... --probe-out <out.ndjson>\n"
            "          [--palette-out <out.ndjson>] [--timing st|legacy]\n"
            "          [--palette-black] [--permissive] [--debug-regs]\n", argv[0]);
            return 2; }
    }
    if (!seed) { fprintf(stderr, "--seed is required\n"); return 2; }
    if (palette_black && legacy) {
        fprintf(stderr, "--palette-black needs --timing st\n"); return 2; }
    if (probe_n && !probe_out) { fprintf(stderr, "--probe needs --probe-out\n"); return 2; }

    {   /* RAM image */
        char *p; long n;
        FILE *f = fopen(seed, "rb");
        if (!f) { perror(seed); return 2; }
        n = fread(ram, 1, RAM_SIZE, f);
        fclose(f);
        if (n != RAM_SIZE) { fprintf(stderr, "seed is %ld bytes, expected %u\n", n, RAM_SIZE); return 2; }
        p = malloc(strlen(seed) + 6);
        sprintf(p, "%s.json", seed);
        js = slurp(p, &len);
        free(p);
    }

    hexdigest(ram, RAM_SIZE, digest);
    {   /* The seed's own hash must match, or nothing downstream means
         * anything.  Check EVERY "sha256" key, not the first: a relayed seed
         * records its parent's hash too, and matching only the first key made
         * a perfectly good seed look corrupt. */
        const char *q = js;
        sha_ok = 0;
        while ((q = strstr(q, "\"sha256\"")) != NULL) {
            const char *d = strstr(q, digest);
            if (d && d - q < 24) { sha_ok = 1; break; }
            q += 8;
        }
        if (!sha_ok) {
            fprintf(stderr, "seed sha256 mismatch: image hashes to %s\n", digest);
            return 2;
        }
    }

    m68k_set_cpu_type(M68K_CPU_TYPE_68000);
    m68k_init();
    m68k_pulse_reset();
    frame_origin = -SEED_CYCLE;
    for (i = 0; i < 16; i++) {
        long v = json_int(js, REGS[i].n, &found);
        if (!found) { fprintf(stderr, "seed json lacks %s\n", REGS[i].n); return 2; }
        m68k_set_reg(REGS[i].r, (unsigned)v);
    }
    sr = (unsigned)json_int(js, "SR", &found);
    if (!found) { fprintf(stderr, "seed json lacks SR\n"); return 2; }
    m68k_set_reg(M68K_REG_SR, sr);           /* before PC: sets the mask and S bit */
    m68k_set_reg(M68K_REG_USP, (unsigned)json_int(js, "USP", &found));
    m68k_set_reg(M68K_REG_ISP, (unsigned)json_int(js, "ISP", &found));
    m68k_set_reg(M68K_REG_PC, (unsigned)json_int(js, "PC", &found));

    /* MFP shadow: a sound effect may already be mid-stream at the seed
     * instant, in which case Timer A has to be ticking from frame 0 or the
     * $6c5b/$6c5c busy latch never clears. */
    mfp_tadr = (uint8_t)json_int(js, "TADR", &found);
    if (!found) { fprintf(stderr, "seed json lacks TADR (re-capture the seed)\n"); return 2; }
    mfp_tbdr = (uint8_t)json_int(js, "TBDR", &found);
    mfp_tbcr = (uint8_t)json_int(js, "TBCR", &found);
    mfp_tacr = (uint8_t)json_int(js, "TACR", &found);
    if (mfp_tacr & 7) tima_reload();

    if (m68k_get_reg(NULL, M68K_REG_PC) != VBL_HANDLER) {
        fprintf(stderr, "seed PC is $%x, expected the VBL handler $%x\n",
                m68k_get_reg(NULL, M68K_REG_PC), VBL_HANDLER);
        return 2;
    }

    if (call_at >= 0) return run_calls((unsigned)call_at, call_in, call_out);

    load_script(script);
    out = tracef ? fopen(tracef, "w") : stdout;
    if (!out) { perror(tracef); return 2; }

    if (dump_pcs) {
        long n;
        unsigned prev = 0; long run = 0;
        for (n = 0; n < dump_pcs; n++) {
            unsigned pc = m68k_get_reg(NULL, M68K_REG_PC) & ADDR_MASK;
            if (pc == prev) run++;
            else {
                if (run) fprintf(stderr, "   (x%ld)\n", run + 1);
                else if (n) fprintf(stderr, "\n");
                fprintf(stderr, "$%06x sr=$%04x", pc, m68k_get_reg(NULL, M68K_REG_SR));
                run = 0;
            }
            prev = pc;
            m68k_execute(1);
        }
        fprintf(stderr, "\n");
        return 0;
    }
    trace_out = out;
    if (disasm_at >= 0) {
        /* Musashi's own disassembler over the seeded RAM: the quickest way to
         * read code at an address a Ghidra import has not reached, which for a
         * raw 1 MB image is most of it. */
        unsigned pc = (unsigned)disasm_at;
        int k;
        for (k = 0; k < disasm_n; k++) {
            char buf[256];
            unsigned len = m68k_disassemble(buf, pc, M68K_CPU_TYPE_68000);
            printf("$%06x  %s\n", pc, buf);
            pc += len ? len : 2;
        }
        return 0;
    }

    /* The seed already sits at the sampling point, so frame 0 is emitted
       directly; every later frame is caught by the hook. */
    if (pal_out || !legacy) pal_init();
    /* A match set-up is entered with the sixteen registers cleared: the exit of
     * the match before ($9802) and the screens between leave them black. */
    if (palette_black) {
        memset(pal_reg, 0, sizeof pal_reg);
        memset(pal_start, 0, sizeof pal_start);
    }
    cur_frame = 0;
    emit_frame(out, 0);
    apply_events(0);
    for (frame = 1; frame < frames; frame++) {
        if (legacy)     /* the VBL one period after the previous sample point */
            run_cycles(frame_cycles);
        else
            run_until(frame_origin + (double)frame * frame_cycles
                      + VBL_AT_CYCLE, 0);
        vbl_pending = 1;
        refresh_irq();
        cur_frame = frame;
        sample_armed = 1; sampled = 0;
        if (legacy) {
            long guard = 0;
            while (!sampled && guard++ < 20000) {
                running = 1;
                cycles_now += m68k_execute(200);
                running = 0;
            }
        } else {
            run_until(1e300, 1);
        }
        if (!sampled) {
            fprintf(stderr, "frame %ld: never reached $%x after the VBL; "
                    "stuck at pc=$%06x sr=$%04x\n", frame, VBL_HANDLER,
                    m68k_get_reg(NULL, M68K_REG_PC) & ADDR_MASK,
                    m68k_get_reg(NULL, M68K_REG_SR));
            return 5;
        }
        pal_next_frame(frame);
        apply_events(frame);
    }
    if (tracef) fclose(out);
    if (ap_script) fclose(ap_script);
    if (probe_out) fclose(probe_out);
    if (pal_out) fclose(pal_out);
    if (unstubbed)
        fprintf(stderr, "note: %ld unstubbed I/O accesses were forgiven (--permissive)\n",
                unstubbed);
    return 0;
}
