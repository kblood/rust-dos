; modex.inc: VGA Mode X, 320 x 240 with 256 colours and square dots, unchained: four planes, pixel x in plane x mod 4,
; byte y * 80 + x / 4 of the plane. Include it in a .COM program (org 0x100, DS = CS). modex_init sets the mode, the memory
; mode and the CRTC timing; the palette is left to the caller.

modex_init:
        mov ax, 0x0013                  ; mode 13h first; then it is changed
        int 0x10
        mov dx, 0x3C4                   ; sequencer index 4 = 0x06: chain-4 off, odd/even off
        mov ax, 0x0604
        out dx, ax
        mov ax, 0x0100                  ; the clock changes only while the sequencer stands still
        out dx, ax
        mov dx, 0x3C2                   ; miscellaneous output: 25 MHz, and the signs that tell a monitor to show 480 lines
        mov al, 0xE3
        out dx, al
        mov dx, 0x3C4
        mov ax, 0x0300
        out dx, ax
        mov dx, 0x3D4                   ; unlock CRTC registers 0 to 7 (index 0x11, bit 7 off)
        mov al, 0x11
        out dx, al
        inc dx
        in al, dx
        and al, 0x7F
        mov ah, al
        dec dx
        mov al, 0x11
        out dx, ax
        mov si, modex_crtc
.crtc_loop:
        lodsw                           ; AL = index, AH = value; 0 ends the table
        test ax, ax
        jz .crtc_done
        mov dx, 0x3D4
        out dx, ax
        jmp .crtc_loop
.crtc_done:
        ret

modex_crtc:
        db 0x06, 0x0D, 0x07, 0x3E, 0x09, 0x41, 0x10, 0xEA, 0x11, 0xAC, 0x12, 0xDF
        db 0x13, 0x28, 0x14, 0x00, 0x15, 0xE7, 0x16, 0x06, 0x17, 0xE3, 0x18, 0xFF, 0x00, 0x00
