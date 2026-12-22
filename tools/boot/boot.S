# The first sector of our own disk images, and of the partition in them. It loads KERNEL.SYS of FreeDOS, which the image
# builder stores in one piece, and starts it the way FreeDOS's own boot sector does: at 0060:0000, drive number in BL.
#
# boot.bin next to this file is the result. To make it again:
#   clang --target=i386-none-elf -c boot.S -o boot.o && llvm-objcopy -O binary boot.o boot.bin
.code16
.intel_syntax noprefix
.set HOME, 0x1FE0               # A segment that the kernel does not overwrite while it is loaded.
.set BASE, 0x7C00
.set AT, 440                    # Filled in by the image builder: first sector of the kernel (4 bytes),
.set COUNT, 444                 # number of sectors (2 bytes).
.set TEXT, 380
.set TRACK, 430
.set HEADS, 432
.set DRIVE, 434
.set NUMBERS, 435

start:
    jmp short begin
    nop
    .org 0x3E                   # Room for what DOS keeps in the first sector of a partition.
begin:
    cli
    cld
    xor ax, ax
    mov ds, ax
    mov si, BASE
    mov di, si
    mov ax, HOME
    mov es, ax
    mov cx, 256
    rep movsw
    .byte 0xEA                  # jmp HOME:moved
    .word BASE + (moved - start), HOME
moved:
    mov ds, ax
    mov ss, ax
    mov bp, BASE
    mov sp, BASE - 0x60
    sti
    mov [bp + DRIVE], dl
    # Sectors of a track and heads, for a BIOS that knows no sector numbers.
    mov ah, 8
    int 0x13
    jc failed
    and cx, 63
    mov [bp + TRACK], cx
    movzx dx, dh
    inc dx
    mov [bp + HEADS], dx
    # Does it know them?
    mov dl, [bp + DRIVE]
    mov ah, 0x41
    mov bx, 0x55AA
    int 0x13
    jc load
    cmp bx, 0xAA55
    jne load
    test cl, 1
    jz load
    inc byte ptr [bp + NUMBERS]
load:
    mov di, 0x60
next:
    mov es, di
    mov eax, [bp + AT]
    cmp byte ptr [bp + NUMBERS], 0
    je by_head
    push 0
    push 0
    push eax
    push es
    push 0
    push 1
    push 16
    mov si, sp
    mov dl, [bp + DRIVE]
    mov ah, 0x42
    int 0x13
    jc failed
    add sp, 16
    jmp loaded
by_head:
    xor edx, edx
    movzx ecx, word ptr [bp + TRACK]
    div ecx
    push dx
    xor edx, edx
    movzx ecx, word ptr [bp + HEADS]
    div ecx
    pop cx
    inc cx                      # sector, from 1
    mov dh, dl                  # head
    mov ch, al                  # cylinder
    shl ah, 6
    or cl, ah
    mov dl, [bp + DRIVE]
    xor bx, bx
    mov ax, 0x0201
    int 0x13
    jc failed
loaded:
    add di, 0x20
    inc dword ptr [bp + AT]
    dec word ptr [bp + COUNT]
    jnz next
    mov bl, [bp + DRIVE]
    .byte 0xEA                  # jmp 0060:0000
    .word 0, 0x60
failed:
    mov si, BASE + TEXT
say:
    lodsb
    test al, al
    jz stop
    mov ah, 0x0E
    mov bx, 7
    int 0x10
    jmp say
stop:
    hlt
    jmp stop
    .org TEXT
    .asciz "The disk with FreeDOS cannot be read."
    .org AT
    .long 0
    .word 0
