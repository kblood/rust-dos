; START.COM: from a .COM program to 32-bit protected mode through a DPMI host, and a test card in Mode X. It needs a DPMI host already loaded (`CWSDPMI.EXE -p -s-`,
; from ../cwsdpmi; any other host with the same interface does). It sets Mode X in real mode, switches to 32-bit
; protected mode through the host, draws the test card with the planes and the DAC, then asks the
; host to call a real-mode routine, which writes SHOT.RAW: the palette as the DAC gives it back, then four planes; ../test/card.py checks it.
;
; STAGE.TXT: each step writes its letter there (the last one written is where the program stopped). Real-mode steps write it
; directly; protected-mode steps call the same routine through DPMI 0301h. The letters: S start, N no host, H host found,
; M Mode X set, E entering the switch, P protected mode (16-bit), Q descriptors set, R 32-bit code, T card drawn, D done,
; F the 16-bit code failed, X the 32-bit code failed.
;
;   build:   nasm -f bin -i bare/lib/ bare/start/start.asm -o START.COM
;   run:     CWSDPMI.EXE -p, then START.COM (exit code 0 written, 1 no DPMI host, 2 DPMI failed in protected mode)
;
; Memory: the code and data are one segment (the .COM image). The 32-bit code and data selectors have the segment's linear base;
; the video selector has base 0 (flat), so the VGA memory is at 0xA0000. The real-mode call structures are in the image.

%macro RMARK 1
        mov byte [mark_char], %1
        call mark_body
%endmacro

%macro PMARK16 1
        mov byte [mark_char], %1
        mov word [mark_call+42], rm_mark
        mov ax, [real_cs]
        mov [mark_call+44], ax
        mov ax, [real_ss]
        mov [mark_call+48], ax
        mov word [mark_call+46], 0xF000
        push es
        push ds
        pop es
        mov di, mark_call
        mov ax, 0x0301
        xor bx, bx
        xor cx, cx
        int 0x31
        pop es
%endmacro

%macro PMARK32 1
        mov byte [mark_char], %1
        mov word [mark_call+42], rm_mark
        mov ax, [real_cs]
        mov [mark_call+44], ax
        mov ax, [real_ss]
        mov [mark_call+48], ax
        mov word [mark_call+46], 0xF000
        mov ax, [sel_data]
        mov es, ax
        mov edi, mark_call
        mov ax, 0x0301
        xor bx, bx
        xor ecx, ecx
        int 0x31
%endmacro

        bits 16
        org 0x100

start:
        ; A .COM program owns all free memory until it gives some back: shrink the block to 64 KB (ES is the PSP now) so the
        ; host's data block can be allocated below (INT 21h AH=48h fails with 0008h, "insufficient memory", without this)
        mov bx, 0x1000
        mov ah, 0x4A
        int 0x21
        mov [real_cs], cs
        mov [real_ss], ss
        mov [rm_call+34], cs            ; the real-mode call's ES, DS, CS, SS, SP and IP (set once, used by 0301h)
        mov [rm_call+36], cs
        mov [rm_call+44], cs
        mov [rm_call+48], ss
        mov word [rm_call+46], 0xF000
        mov word [rm_call+42], rm_dump
        RMARK 'S'

        xor eax, eax
        mov ax, cs
        shl eax, 4
        mov [lin_base], eax             ; linear address of the segment

        mov ax, 0x1687                  ; is a DPMI host here? ES:DI = the mode switch, SI = paragraphs of host data
        int 0x2F
        test ax, ax
        jnz nohost
        RMARK 'H'
        mov [entry_off], di
        mov [entry_seg], es
        test si, si
        jz .no_data
        mov bx, si
        mov ah, 0x48
        int 0x21
        jc nohost
        mov es, ax                      ; the host's data block is in ES for the switch
.no_data:
        call modex_init                 ; Mode X, 320 x 240, in real mode
        RMARK 'M'
        RMARK 'E'
        ; AX = 1: a 32-bit client. CWSDPMI's entry tests bit 0 and refuses AX = 0 ("16-bit DPMI unsupported.", exit 4C01).
        ; Its client CODE descriptor is always 16-bit (base = our CS * 16), so the code after the call stays 16-bit; the data and
        ; stack descriptors are 32-bit, and the 32-bit code below gets its own descriptor and a far jump.
        mov ax, 1
        call far [entry_off]            ; to protected mode, and back here
        jmp pm16

nohost:
        ; STAGE.TXT gets N and the AX the host check returned as four hex digits: 1687 means no handler answered INT 2Fh at all
        mov bx, ax
        mov cx, 4
        mov di, mark_char+1
.hex:
        rol bx, 4
        mov al, bl
        and al, 0x0F
        add al, '0'
        cmp al, '9'
        jbe .digit
        add al, 7
.digit:
        mov [di], al
        inc di
        loop .hex
        mov byte [mark_char], 'N'
        mov word [mark_len], 5
        call mark_body
        mov dx, msg_nohost
        mov ah, 0x09
        int 0x21
        mov ax, 0x4C01
        int 0x21

%include "modex.inc"

; Sets a descriptor: base (high word, low word), limit 4 GB, access byte, flags byte.
%macro SETDESC 5
        mov bx, [%1]
        mov ax, 0x0007                  ; set base address
        mov cx, [%2]
        mov dx, [%3]
        int 0x31
        mov bx, [%1]
        mov ax, 0x0008                  ; set limit
        mov cx, 0xFFFF
        mov dx, 0xFFFF
        int 0x31
        mov bx, [%1]
        mov ax, 0x0009                  ; set access rights (CL) and flags (CH)
        mov cl, %4
        mov ch, %5
        int 0x31
%endmacro

pm16:
        PMARK16 'P'
        mov ax, 0x0000                  ; three descriptors in a row: code, data, video
        mov cx, 3
        int 0x31
        jc pm_fail
        mov [sel_code], ax
        add ax, 8
        mov [sel_data], ax
        add ax, 8
        mov [sel_vga], ax
        SETDESC sel_code, lin_base+2, lin_base, 0xFA, 0xC0 ; code, 32-bit, ring 3, at the segment's base
        SETDESC sel_data, lin_base+2, lin_base, 0xF2, 0xC0 ; data, 32-bit, at the segment's base
        SETDESC sel_vga, zero, zero, 0xF2, 0xC0            ; flat: VGA at 0xA0000
        PMARK16 'Q'
        mov ax, [sel_code]
        mov [pm_ptr+4], ax
        o32 jmp far [pm_ptr]            ; into the 32-bit code below

pm_fail:
        PMARK16 'F'
        mov dx, msg_pm
        mov ah, 0x09
        int 0x21
        mov ax, 0x4C02
        int 0x21

; The real-mode routine the host calls (DPMI 0301h, far return): writes SHOT.RAW from the DAC and the VGA planes.
rm_dump:
        push cs
        pop ds
        push cs
        pop es
        mov ah, 0x3C
        xor cx, cx
        mov dx, fname
        int 0x21
        jc .done
        mov [handle], ax

        mov dx, 0x3C7                   ; the palette, as the DAC gives it back
        xor al, al
        out dx, al
        mov dx, 0x3C9
        mov cx, 768
        mov di, pal
.read:
        in al, dx
        stosb
        loop .read
        mov bx, [handle]
        mov ah, 0x40
        mov cx, 768
        mov dx, pal
        int 0x21
        jc .done

        mov word [plane], 0
.dump_plane:
        mov dx, 0x3CE                   ; read map select = plane
        mov al, 4
        mov ah, [plane]
        out dx, ax
        mov word [vga_off], 0
        mov word [chunks], 4
.chunk:
        mov si, [vga_off]
        push ds
        mov ax, 0xA000
        mov ds, ax
        mov di, chunk_buf
        mov cx, 4800
        rep movsb
        pop ds
        mov [vga_off], si
        mov bx, [handle]
        mov ah, 0x40
        mov cx, 4800
        mov dx, chunk_buf
        int 0x21
        jc .done
        dec word [chunks]
        jnz .chunk
        inc word [plane]
        cmp word [plane], 4
        jb .dump_plane

        mov bx, [handle]
        mov ah, 0x3E
        int 0x21
.done:
        retf

; STAGE.TXT: one letter in a new file (real mode; DS is set here).
mark_body:
        push ds
        push es
        push cs
        pop ds
        mov ah, 0x3C
        xor cx, cx
        mov dx, stage_name
        int 0x21
        jc .out
        mov bx, ax
        mov ah, 0x40
        mov cx, [mark_len]
        mov dx, mark_char
        int 0x21
        mov ah, 0x3E
        int 0x21
.out:
        pop es
        pop ds
        ret

rm_mark:                                ; the same, called by the host (far return)
        call mark_body
        retf

; ---- 32-bit protected mode from here on ----

        bits 32
pm32_entry:
        PMARK32 'R'
        mov ax, [sel_data]
        mov ds, ax
        mov ax, [sel_vga]
        mov es, ax

        ; palette, entries 0 to 255: 3 bits red, 3 bits green, 2 bits blue, as 6-bit DAC values
        mov dx, 0x3C8
        xor al, al
        out dx, al
        inc dx
        xor ebx, ebx
.pal:
        mov al, bl
        shr al, 5
        mov cl, 9
        mul cl
        out dx, al
        mov al, bl
        shr al, 2
        and al, 7
        mov cl, 9
        mul cl
        out dx, al
        mov al, bl
        and al, 3
        mov cl, 21
        mul cl
        out dx, al
        inc ebx
        cmp ebx, 256
        jb .pal

        ; the four planes, through the map mask (sequencer index 2)
        xor ebp, ebp
.plane:
        mov ecx, ebp
        mov ah, 1
        shl ah, cl
        mov al, 2
        mov dx, 0x3C4
        out dx, ax
        mov edi, 0xA0000
        mov ecx, 19200
        xor al, al
        rep stosb                       ; clear the plane
        mov edi, 0xA0000
        xor esi, esi                    ; y, 0 to 239
.y:
        xor ebx, ebx                    ; k, 0 to 79
.k:
        mov eax, ebx
        shl eax, 2
        add eax, ebp                    ; x = 4 k + plane
        cmp esi, 180
        jae .panel
        mov cl, 40
        div cl                          ; room: (x / 40) * 32 + (y / 5) mod 32
        shl al, 5
        mov dl, al
        mov eax, esi
        mov cl, 5
        div cl
        and al, 31
        add al, dl
        jmp .put
.panel:
        mov cl, 20
        div cl                          ; panel: 240 + x / 20
        add al, 240
.put:
        stosb
        inc ebx
        cmp ebx, 80
        jb .k
        inc esi
        cmp esi, 240
        jb .y
        inc ebp
        cmp ebp, 4
        jb .plane
        PMARK32 'T'

        ; the real-mode routine writes SHOT.RAW: the call structure is in the image, ES:EDI points to it
        mov ax, [sel_data]
        mov es, ax
        mov edi, rm_call
        mov ax, 0x0301                  ; call a real-mode procedure with far return
        xor bx, bx
        xor ecx, ecx
        int 0x31
        jc .fail
        PMARK32 'D'
        mov ax, 0x0003                  ; back to the 80 x 25 text mode before leaving: DOS prints in it, and the batch goes on
        int 0x10
        mov ax, 0x4C00
        int 0x21
.fail:
        PMARK32 'X'
        mov ax, 0x0003
        int 0x10
        mov ax, 0x4C02
        int 0x21

; ---- data ----

        bits 16
lin_base:   dd 0
zero:       dw 0
real_cs:    dw 0
real_ss:    dw 0
entry_off:  dw 0
entry_seg:  dw 0
sel_code:   dw 0
sel_data:   dw 0
sel_vga:    dw 0
pm_ptr:     dd pm32_entry
            dw 0
msg_nohost: db 'No DPMI host: load CWSDPMI first (CWSDPMI.EXE -p)', 13, 10, '$'
msg_pm:     db 'DPMI failed in protected mode', 13, 10, '$'
fname:      db 'SHOT.RAW', 0
stage_name: db 'STAGE.TXT', 0
mark_char:  db '?', '????'
mark_len:   dw 1
handle:     dw 0
chunks:     dw 0
vga_off:    dw 0
plane:      dw 0
; The real-mode call structure of DPMI 0301h (50 bytes): EDI ESI EBP reserved EBX EDX ECX EAX, FLAGS ES DS FS GS IP CS SP SS.
rm_call:    times 50 db 0
mark_call:  times 50 db 0
pal:        times 768 db 0
chunk_buf:  times 4800 db 0
