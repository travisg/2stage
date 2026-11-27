/*
 * Runs the Nexys A7 top with its UART pins attached to 115200 8N1 at the
 * 50 MHz cpu clock: uart_tx_o is decoded and each byte written to stdout,
 * and uart_rx_i is driven from an input file.
 *
 * usage: Vtop [-n bytes] [-i file] [-s] [-c max_cycles]
 *   -n  stop after this many output bytes (default 64, without -i)
 *   -i  send this file. Each line, through its LF or CR, goes out back to back
 *       about 1% faster than 115200; before the next line the harness waits
 *       for the output to be idle for 20 bit times. The run ends once the input
 *       is sent and the output has been idle for 50 bit times.
 *   -s  set sw[0], the slow-step switch
 *   -c  give up after this many clocks (default 50M, 2G with -s)
 *
 * Exits nonzero on a framing error on uart_tx_o (start bit not low at mid-bit,
 * or stop bit not high), or if the run hits the cycle limit first.
 */
#include <cstdio>
#include <cstdlib>
#include <cstdint>
#include <cstring>
#include <vector>
#include "Vtop.h"
#include "verilated.h"

static const int DIV = (50000000 + 115200 / 2) / 115200;
static const int SEND_DIV = DIV - DIV / 100;

int main(int argc, char **argv) {
    Verilated::commandArgs(argc, argv);

    int want = 64;
    bool slow = false;
    uint64_t max_cycles = 0;
    const char *infile = nullptr;
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "-n") && i + 1 < argc) want = atoi(argv[++i]);
        else if (!strcmp(argv[i], "-i") && i + 1 < argc) infile = argv[++i];
        else if (!strcmp(argv[i], "-s")) slow = true;
        else if (!strcmp(argv[i], "-c") && i + 1 < argc) max_cycles = strtoull(argv[++i], nullptr, 0);
    }
    if (!max_cycles) max_cycles = slow ? 2000000000ull : 50000000ull;

    std::vector<uint8_t> input;
    if (infile) {
        FILE *f = fopen(infile, "rb");
        if (!f) {
            perror(infile);
            return 1;
        }
        int c;
        while ((c = fgetc(f)) != EOF)
            input.push_back(c);
        fclose(f);
    }

    Vtop *top = new Vtop;
    top->rstn_i = 1;
    top->sw_i = slow ? 1 : 0;
    top->uart_rx_i = 1;
    top->clk_i = 0;
    top->eval();

    /* receive side, decoding uart_tx_o */
    int got = 0;
    bool in_frame = false;
    uint64_t start = 0;
    int prev_tx = 1;
    unsigned byte = 0;
    uint64_t last_busy = 0;

    /* send side, driving uart_rx_i */
    size_t in_pos = 0;
    int send_bit = -1; /* -1 idle, else 0 start, 1-8 data, 9 stop */
    uint64_t send_t = 0;
    unsigned send_byte = 0;
    bool line_sent = false;

    bool done = false;
    uint64_t cycle;
    for (cycle = 0; cycle < max_cycles && !done; cycle++) {
        uint64_t idle = cycle - last_busy;

        if (send_bit < 0 && in_pos < input.size() && (!line_sent || idle >= 20ull * DIV)) {
            send_byte = input[in_pos++];
            send_bit = 0;
            send_t = cycle;
            line_sent = send_byte == '\n' || send_byte == '\r';
        }
        if (send_bit >= 0) {
            int level = send_bit == 0 ? 0 : send_bit == 9 ? 1 : (send_byte >> (send_bit - 1)) & 1;
            top->uart_rx_i = level;
            if (cycle - send_t + 1 >= (uint64_t)SEND_DIV) {
                send_bit = send_bit == 9 ? -1 : send_bit + 1;
                send_t = cycle + 1;
            }
        } else {
            top->uart_rx_i = 1;
        }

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
        if (in_frame || !tx)
            last_busy = cycle;
        prev_tx = tx;

        if (infile)
            done = in_pos == input.size() && send_bit < 0 && idle >= 50ull * DIV;
        else
            done = got >= want;
    }

    top->final();
    delete top;

    if (!done) {
        if (infile)
            fprintf(stderr, "cycle limit: sent %zu of %zu input bytes\n", in_pos, input.size());
        else
            fprintf(stderr, "cycle limit: only %d of %d bytes\n", got, want);
        return 1;
    }
    return 0;
}
