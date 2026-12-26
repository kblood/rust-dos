; sound.asm: a tone on the Sound Blaster from a ring in DOS memory (../lib/sb.inc), for about two seconds. Writes SOUND.TXT: "found 1",
; and how many samples the card took and how many ticks of the BIOS clock (18.2 a second) went by.
;
;   build:   nasm -f bin -i <folder lib>/ sound.asm -o SOUND.COM

        org 0x100
RING    equ 16000
RATE    equ 20000

start:
        mov bx, 0x1000                  ; the program keeps 64 KB
        mov ah, 0x4A
        int 0x21
        mov bx, RING / 8                ; twice the ring: one half of it lies within 64 KB
        mov ah, 0x48
        int 0x21
        jc .report
        mov bx, ax
        mov dx, ax
        and dx, 0x0FFF
        cmp dx, 0x1000 - RING / 16
        jbe .fits
        add bx, RING / 16
.fits:
        mov [ring], bx
        mov es, bx                      ; a square wave of 500 Hz
        xor di, di
        cld
.wave:
        mov ax, di
        mov cx, 40
        xor dx, dx
        div cx
        cmp dx, 20
        mov al, 0x80 + 40
        jb .put
        mov al, 0x80 - 40
.put:
        stosb
        cmp di, RING
        jb .wave
        mov ax, cs
        mov es, ax                      ; the PSP
        call sb_find
        jc .report
        mov byte [found], '1'
        mov ax, [ring]
        mov cx, RING
        mov bl, 256 - 1000000 / RATE
        call sb_start
        push es
        mov ax, 0x40
        mov es, ax
        mov bx, [es:0x6C]
.look:
        call sb_look
        mov cx, ax
        sub cx, [last]
        jnc .on
        add cx, RING
.on:
        mov [last], ax
        add [samples], cx
        adc word [samples + 2], 0
        mov ax, [es:0x6C]
        sub ax, bx
        cmp ax, 36
        jb .look
        mov [ticks], ax
        pop es
        call sb_stop
.report:
        mov ax, cs
        mov es, ax
        mov ax, [samples]
        mov dx, [samples + 2]
        mov di, text_samples
        call number
        mov ax, [ticks]
        xor dx, dx
        mov di, text_ticks
        call number
        mov ah, 0x3C
        xor cx, cx
        mov dx, name
        int 0x21
        mov bx, ax
        mov ah, 0x40
        mov cx, text_end - text
        mov dx, text
        int 0x21
        mov ah, 0x3E
        int 0x21
        mov ax, 0x4C00
        int 0x21

; DX:AX in six digits at DI
number:
        add di, 5
        mov cx, 6
        mov bx, 10
.digit:
        push ax
        mov ax, dx
        xor dx, dx
        div bx
        mov si, ax
        pop ax
        div bx
        add dl, '0'
        mov [di], dl
        dec di
        mov dx, si
        loop .digit
        ret

        %include "sb.inc"

name:         db 'SOUND.TXT', 0
text:         db 'found '
found:        db '0', 13, 10, 'samples '
text_samples: db '000000', 13, 10, 'ticks '
text_ticks:   db '000000', 13, 10
text_end:
ring:         dw 0
last:         dw 0
samples:      dd 0
ticks:        dw 0
