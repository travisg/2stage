/* Copyright 2014 Brian Swetland <swetland@frotz.net>
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

/* reusable verilator sim driver
 * - expects the top module to be sim(clk);
 * - provides clk to module
 * - handles vcd tracing if compiled with TRACE
 * - allows tracefilename to be specified via -o
*/

#include <sys/types.h>
#include <unistd.h>
#include <fcntl.h>

#include "Vsim.h"
#include "Vsim__Dpi.h"
#include "verilated.h"
#include <verilated_vcd_c.h>
#include "svdpi.h"

static uint16_t memory[65536];

static uint64_t now = 0;
static bool memtrace = false;

extern "C" void dpi_mem_write(const svLogicVecVal* i, const svLogicVecVal* addr, const svLogicVecVal* data, const svLogicVecVal* be)
{
    int addr_val = addr->aval & 0xffff;
    int data_val = data->aval & 0xffff;
    int be_val = be->aval & 3;
    uint16_t old = memory[addr_val];
    uint16_t mask = (be_val & 1 ? 0x00ff : 0) | (be_val & 2 ? 0xff00 : 0);
    memory[addr_val] = (old & ~mask) | (data_val & mask);

    if (memtrace) {
        fprintf(stderr, "%lu W %d: addr 0x%04x, data 0x%04x, be %d\n", now, i->aval, addr_val, data_val, be_val);
    }
}

extern "C" void dpi_mem_read(const svLogicVecVal* i, const svLogicVecVal* addr, svLogicVecVal* data)
{
    int addr_val = addr->aval & 0xffff;
    data->aval = memory[addr_val];
    data->bval = 0;

    if (memtrace) {
        fprintf(stderr, "%lu R %d: addr 0x%04x, data 0x%04x\n", now, i->aval, addr_val, data->aval);
    }
}

int main(int argc, char **argv) {
    const char *vcdname = "sim_trace.vcd";
    const char *memname = NULL;
    const char *omemname = NULL;

    while (argc > 1) {
        if (!strcmp(argv[1], "-o")) {
#if TRACE
            if (argc < 3) {
                fprintf(stderr,"error: -o requires argument\n");
                return -1;
            }
            vcdname = argv[2];
            argv += 2;
            argc -= 2;
#else
            fprintf(stderr,"error: no trace support\n");
            return -1;
#endif
        } else if (!strcmp(argv[1], "-tm")) {
            memtrace = true;
            argv += 1;
            argc -= 1;
        } else if (!strcmp(argv[1], "-im")) {
            if (argc < 3) {
                fprintf(stderr, "error: -im requires argument\n");
                return -1;
            }
            memname = argv[2];
            argv += 2;
            argc -= 2;
        } else if (!strcmp(argv[1], "-om")) {
            if (argc < 3) {
                fprintf(stderr, "error: -om requires argument\n");
                return -1;
            }
            omemname = argv[2];
            argv += 2;
            argc -= 2;
        } else {
            break;
        }
    }

    if (memname) {
        /* load memory from .hex file */
        FILE *fp = fopen(memname, "r");
        if (!fp) {
            fprintf(stderr, "cannot open '%s' for reading\n", memname);
            return -1;
        }

        char line[256];
        uint16_t addr = 0;
        while (fgets(line, sizeof(line), fp)) {
            uint32_t data;
            int ret = sscanf(line, "%x", &data);
            if (ret != 1)
                break;

            memory[addr] = data & 0xffff;
            addr++;
        }

        fclose(fp);
    }

    Verilated::commandArgs(argc, argv);
    Verilated::debug(0);
    Verilated::randReset(2);

    Vsim *sim = new Vsim;
    sim->rst = 1;
    sim->clk = 0;

#if TRACE
    Verilated::traceEverOn(true);
    VerilatedVcdC* tfp = new VerilatedVcdC;
    sim->trace(tfp, 99);
    tfp->open(vcdname);
#endif

    while (!Verilated::gotFinish()) {
        sim->clk = !sim->clk;
        sim->eval();
        now += 5;

        if (now > 20)
            sim->rst = 0;

#if TRACE
        tfp->dump(now);
#endif

        if (now > 10000000 * 10)
            break;
    }
#if TRACE
    tfp->close();
#endif
    sim->final();
    delete sim;

    if (omemname != NULL) {
        int fd = open(omemname, O_WRONLY | O_CREAT | O_TRUNC, 0640);
        if (fd < 0) {
            fprintf(stderr, "cannot open '%s' for writing\n", omemname);
            return -1;
        }
        if (write(fd, memory, sizeof(memory)) < 0) {
            fprintf(stderr, "error writing to '%s'\n", omemname);
        }
        close(fd);
    }

    return 0;
}

