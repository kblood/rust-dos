; sb.inc: 8-bit sound on a Sound Blaster 2.0 or better, from a ring of bytes in DOS memory that the card reads round and round by DMA.
; Nobody has to answer an interrupt: the program asks sb_look where the card is and writes ahead of it. Real mode, 16-bit code; include
; it in a .COM program (org 0x100, DS = CS). A 32-bit program calls these through DPMI 0301h.
;
;   sb_find   ES = the program's PSP. Reads BLASTER in the environment and wakes the card up. Carry: there is none that can do this
;             (no BLASTER, no answer, or a DSP before version 2.00, which has no endless DMA). Changes AX, BX, CX, DX, SI, DI, ES.
;   sb_start  AX = the segment of the ring, CX = its length in bytes (a ring must not cross a border of 64 KB of the address space),
;             BL = 256 - 1000000 / samples a second. The ring begins to sound at once: fill it with SB_SILENCE first.
;   sb_look   AX = the place in the ring that the card reads next. Also tells the card that its interrupt was seen.
;   sb_stop   silence, and no more DMA. Call it before the ring is given back, and before the program ends.
;
; After sb_find found nothing the other three do nothing (sb_look gives 0).

SB_SILENCE equ 0x80

sb_find:
        mov word [sb_port], 0
        mov ax, [es:0x2C]               ; the environment: strings with a 0 behind each, and one more at the end
        mov es, ax
        xor di, di
        cld
.string:
        cmp byte [es:di], 0
        je .none
        mov si, sb_name
        mov cx, sb_name_end - sb_name
        push di
        repe cmpsb
        pop bx
        je .parse                       ; ES:DI: behind the =
        mov di, bx
        xor al, al
        mov cx, 0xFFFF
        repne scasb
        jmp .string
.none:
        stc
        ret
.parse:                                 ; "A220 I5 D1 H5 T6": A is hexadecimal, D one digit
        xor bx, bx                      ; the port
        mov dl, 1                       ; the DMA channel
.word:
        mov al, [es:di]
        test al, al
        jz .read
        inc di
        and al, 0xDF
        cmp al, 'A'
        je .port
        cmp al, 'D'
        jne .skip
        mov dl, [es:di]
        sub dl, '0'
.skip:                                  ; to the next word
        mov al, [es:di]
        test al, al
        jz .read
        inc di
        cmp al, ' '
        jne .skip
        jmp .word
.port:
        mov al, [es:di]
        cmp al, '0'
        jb .skip
        sub al, '0'
        cmp al, 9
        jbe .digit
        and al, 0xDF
        sub al, 'A' - '0' - 10
        cmp al, 15
        ja .skip
.digit:
        xor ah, ah
        shl bx, 4
        add bx, ax
        inc di
        jmp .port
.read:
        test bx, bx
        jz .none
        cmp dl, 3
        ja .none
        cmp dl, 2                       ; the diskettes'
        je .none
        mov [sb_dma], dl
        mov [sb_port], bx
        call sb_reset
        jc .gone
        mov al, 0xE1                    ; the version of the DSP: major, minor
        call sb_write
        call sb_read
        jc .gone
        mov bl, al
        call sb_read
        cmp bl, 2
        jb .gone
        clc
        ret
.gone:
        mov word [sb_port], 0
        stc
        ret

sb_start:
        cmp word [sb_port], 0
        jne .there
        ret
.there:
        mov [sb_length], cx
        ; the DMA controller: one channel of 8 bits, from memory to the card, round and round
        mov dx, ax
        shr dx, 12                      ; the page
        shl ax, 4                       ; the place in it
        push dx
        push ax
        mov al, [sb_dma]
        or al, 4
        out 0x0A, al                    ; the channel rests
        xor al, al
        out 0x0C, al                    ; low bytes first
        mov al, [sb_dma]
        or al, 0x58
        out 0x0B, al
        movzx dx, byte [sb_dma]
        shl dx, 1
        pop ax
        out dx, al
        mov al, ah
        out dx, al
        inc dx
        mov ax, [sb_length]
        dec ax
        out dx, al
        mov al, ah
        out dx, al
        mov si, sb_pages
        movzx ax, byte [sb_dma]
        add si, ax
        movzx dx, byte [si]
        pop ax
        out dx, al
        mov al, [sb_dma]
        out 0x0A, al                    ; it runs
        ; the card
        mov al, 0xD1                    ; the speaker
        call sb_write
        mov al, 0x40
        call sb_write
        mov al, bl
        call sb_write
        mov al, 0x48                    ; how much there is between two interrupts: the whole ring
        call sb_write
        mov ax, [sb_length]
        dec ax
        call sb_write
        mov al, ah
        call sb_write
        mov al, 0x1C                    ; 8 bits, endless
        call sb_write
        ret

sb_look:
        cmp word [sb_port], 0
        jne .there
        xor ax, ax
        ret
.there:
        push bx
        push cx
        push dx
        mov dx, [sb_port]
        add dx, 0x0E
        in al, dx                       ; its interrupt was seen
        movzx dx, byte [sb_dma]
        shl dx, 1
        inc dx
        mov cx, 8
        pushf
        cli
.again:                                 ; the count runs on between its two bytes: until two readings are near each other
        xor al, al
        out 0x0C, al
        in al, dx
        mov ah, al
        in al, dx
        xchg al, ah
        mov bx, ax
        in al, dx
        mov ah, al
        in al, dx
        xchg al, ah
        sub bx, ax
        cmp bx, 64
        jb .good
        loop .again
.good:
        popf
        mov bx, [sb_length]
        dec bx
        sub bx, ax                      ; the count goes down from the length less one
        mov ax, bx
        cmp ax, [sb_length]
        jb .in
        xor ax, ax                      ; between two rounds
.in:
        pop dx
        pop cx
        pop bx
        ret

sb_stop:
        cmp word [sb_port], 0
        je .none
        call sb_reset
        mov al, [sb_dma]
        or al, 4
        out 0x0A, al
.none:
        ret

; Wakes the DSP up; carry: nobody answers. A reset also ends what it plays.
sb_reset:
        mov dx, [sb_port]
        add dx, 6
        mov al, 1
        out dx, al
        mov cx, 100                     ; at least 3 microseconds
.wait:
        in al, dx
        loop .wait
        xor al, al
        out dx, al
        call sb_read
        jc .none
        cmp al, 0xAA
        jne .none
        clc
        ret
.none:
        stc
        ret

; AL to the DSP, as soon as it takes it.
sb_write:
        push cx
        push dx
        push ax
        mov dx, [sb_port]
        add dx, 0x0C
        mov cx, 0xFFFF
.busy:
        in al, dx
        test al, al
        jns .free
        loop .busy
.free:
        pop ax
        out dx, al
        pop dx
        pop cx
        ret

; AL from the DSP; carry: nothing came.
sb_read:
        push cx
        push dx
        mov dx, [sb_port]
        add dx, 0x0E
        mov cx, 0xFFFF
.empty:
        in al, dx
        test al, al
        js .there
        loop .empty
        pop dx
        pop cx
        stc
        ret
.there:
        sub dl, 4
        in al, dx
        pop dx
        pop cx
        clc
        ret

sb_name:   db 'BLASTER='
sb_name_end:
sb_pages:  db 0x87, 0x83, 0x81, 0x82    ; the port with the page of each channel
sb_port:   dw 0                         ; 0: there is no card
sb_length: dw 1
sb_dma:    db 1
