# Load nexsys-a7.runs/impl_1/top.bit into the board over JTAG (volatile; a
# power cycle reverts to whatever the flash holds).
#
#   cd rtl/nexsys-a7
#   vivado -mode batch -source program.tcl < /dev/null

set dir [file dirname [file normalize [info script]]]
open_hw_manager
connect_hw_server
open_hw_target
set dev [lindex [get_hw_devices xc7a100t*] 0]
current_hw_device $dev
set_property PROGRAM.FILE $dir/nexsys-a7.runs/impl_1/top.bit $dev
program_hw_devices $dev
close_hw_manager
