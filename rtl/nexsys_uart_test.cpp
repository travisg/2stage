/*
 * Runs the Nexys A7 top and decodes its uart_tx_o pin as 115200 8N1 at the
 * 50 MHz cpu clock, writing each received byte to stdout.
 *
 * usage: Vtop [-n bytes] [-s] [-c max_cycles]
 *   -n  stop after this many bytes (default 64)
 *   -s  set sw[0], the slow-step switch
 *   -c  give up after this many clocks (default 10M, 2G with -s)
 *
 * Exits nonzero on a framing error (start bit not low at mid-bit, or stop
 * bit not high) or if the byte count isn't reached.
 */
#include <cstdio>
#include <cstdlib>
#include <cstdint>
#include <cstring>
#include "Vtop.h"
#include "verilated.h"

static const int DIV = (50000000 + 115200 / 2) / 115200;

int main(int argc, char **argv) {
    Verilated::commandArgs(argc, argv);

    int want = 64;
    bool slow = false;
    uint64_t max_cycles = 0;
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "-n") && i + 1 < argc) want = atoi(argv[++i]);
        else if (!strcmp(argv[i], "-s")) slow = true;
        else if (!strcmp(argv[i], "-c") && i + 1 < argc) max_cycles = strtoull(argv[++i], nullptr, 0);
    }
    if (!max_cycles) max_cycles = slow ? 2000000000ull : 10000000ull;

    Vtop *top = new Vtop;
    top->rstn_i = 1;
    top->sw_i = slow ? 1 : 0;
    top->clk_i = 0;
    top->eval();

    int got = 0;
    bool in_frame = false;
    uint64_t start = 0;
    int prev_tx = 1;
    unsigned byte = 0;

    for (uint64_t cycle = 0; cycle < max_cycles && got < want; cycle++) {
        top->clk_i = 1;
        top->eval();
        top->clk_i = 0;
        top->eval();

        int tx = top->uart_tx_o;
        if (!in_frame) {
            if (prev_tx && !tx) {
                in_frame = true;
                start = cycle;
                byte = 0;
            }
        } else {
            /* sample mid-bit: bit k (0 = start, 1-8 data, 9 stop) */
            uint64_t t = cycle - start;
            if (t >= (uint64_t)DIV / 2 && (t - DIV / 2) % DIV == 0) {
                int k = (t - DIV / 2) / DIV;
                if (k == 0 && tx) {
                    fprintf(stderr, "framing error: start bit high at cycle %llu\n", (unsigned long long)cycle);
                    return 1;
                } else if (k >= 1 && k <= 8) {
                    byte |= tx << (k - 1);
                } else if (k == 9) {
                    if (!tx) {
                        fprintf(stderr, "framing error: stop bit low at cycle %llu\n", (unsigned long long)cycle);
                        return 1;
                    }
                    putchar(byte);
                    fflush(stdout);
                    got++;
                    in_frame = false;
                }
            }
        }
        prev_tx = tx;
    }

    top->final();
    delete top;

    if (got < want) {
        fprintf(stderr, "only %d of %d bytes before the cycle limit\n", got, want);
        return 1;
    }
    return 0;
}
