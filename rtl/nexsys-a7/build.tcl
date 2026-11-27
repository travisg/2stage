# Build the bitstream with a program from src/ loaded into RAM.
#
#   cd rtl/nexsys-a7
#   vivado -mode batch -source build.tcl -tclargs [prog] < /dev/null
#
# prog names src/<prog>.hex (default test); run make -C ../../src first. The
# bitstream is nexsys-a7.runs/impl_1/top.bit and the timing summary
# nexsys-a7.runs/impl_1/timing.rpt. The MEMH_FILE generic is cleared again
# afterwards so the .xpr doesn't record the last program built.

set prog [expr {$argc > 0 ? [lindex $argv 0] : "test"}]
set dir [file dirname [file normalize [info script]]]
if {![file exists $dir/../../src/$prog.hex]} {
    error "no src/$prog.hex; run make -C ../../src"
}

open_project $dir/nexsys-a7.xpr
set_property generic "MEMH_FILE=\"../../../../src/$prog.hex\"" [current_fileset]
reset_run synth_1
launch_runs impl_1 -to_step write_bitstream -jobs 8
wait_on_run impl_1

# read the status before clearing the generic, which marks the runs out of date
set status [get_property STATUS [get_runs impl_1]]
set_property generic {} [current_fileset]
puts "impl_1: $status"
if {![string match "*write_bitstream Complete*" $status]} {
    error "implementation failed"
}
open_checkpoint $dir/nexsys-a7.runs/impl_1/top_routed.dcp
report_timing_summary -file $dir/nexsys-a7.runs/impl_1/timing.rpt
puts "WNS [get_property SLACK [get_timing_paths -max_paths 1 -setup]] ns, WHS [get_property SLACK [get_timing_paths -max_paths 1 -hold]] ns"
