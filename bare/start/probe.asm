; probe.asm: what INT 2Fh looks like to a program, and the DPMI installation check, printed on the screen.
; Run it before and after CWSDPMI.EXE -p: the INT 2Fh vector must change if the TSR hooked the multiplex interrupt, and AX=0
; from INT 2Fh AX=1687h means a DPMI host answered. Only a tool for looking for faults: no game needs it.
        org 0x100
        cpu 386

%macro SHOWW 2
        mov dx, %1
        mov ah, 0x09
        int 0x21
        mov ax, %2
        call hex4
%endmacro

start:
        mov ax, 0x352F                  ; get the INT 2Fh vector: ES:BX
        int 0x21
        mov [v_seg], es
        mov [v_off], bx
        mov ax, 0x1687                  ; the DPMI installation check
        int 0x2F
        mov [r_ax], ax
        mov [r_si], si
        mov [r_es], es
        mov [r_di], di

        SHOWW s_vec, [v_seg]
        mov dx, s_colon
        mov ah, 0x09
        int 0x21
        mov ax, [v_off]
        call hex4
        SHOWW s_ax, [r_ax]
        SHOWW s_es, [r_es]
        SHOWW s_di, [r_di]
        SHOWW s_si, [r_si]
        mov dx, s_crlf
        mov ah, 0x09
        int 0x21

        mov ax, 0x4C00
        int 0x21

; print the 16-bit value in AX as four hex digits and a space
hex4:
        push ax
        push bx
        push cx
        push dx
        mov bx, ax
        mov cx, 4
.digit:
        rol bx, 4
        mov dl, bl
        and dl, 0x0F
        add dl, '0'
        cmp dl, '9'
        jbe .put
        add dl, 7
.put:
        mov ah, 0x02
        int 0x21
        loop .digit
        mov dl, ' '
        mov ah, 0x02
        int 0x21
        pop dx
        pop cx
        pop bx
        pop ax
        ret

s_vec  db 'INT2F vector ', '$'
s_colon db ':', '$'
s_ax    db '  AX=', '$'
s_es    db ' ES=', '$'
s_di    db ' DI=', '$'
s_si    db ' SI=', '$'
s_crlf  db 13, 10, '$'

v_seg   dw 0
v_off   dw 0
r_ax    dw 0
r_es    dw 0
r_di    dw 0
r_si    dw 0
