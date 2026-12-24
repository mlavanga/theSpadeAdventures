# Lets the desktop program start on a Linux that is a few years old.
#
# The C library of this computer has made these functions anew. A program that is linked here asks for the new ones, and an older system
# does not even start it. Every system for x86-64 still has the first version of them, so whoever calls one is led there. They calculate
# the same. `xtask/src/linux.rs` builds this file and looks whether the finished program asks for anything newer.

.macro old name
.globl \name
.hidden \name                   # without this line the program would call itself for ever
.type \name, @function
\name:
    jmp first_\name@PLT
.size \name, . - \name
.symver first_\name, \name@GLIBC_2.2.5
.endm

.text
old acosf
old acoshf
old asinf
old atan2f
old coshf
old hypotf
old log10f
old sinhf

.section .note.GNU-stack, "", @progbits
