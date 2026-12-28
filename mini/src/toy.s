; The toy of docs/research/checker-design.md, section 4: four banks, mapper 2, one goal byte, handlers that nest while A is held.
; The builds TRUE, EVERY, PEEK2 and PEEK4 are that listing byte for byte; build.sh knows their hashes. The other two are ours:
;   ANY=1     reset clears SLOTS and GOAL, so that the invariant holds from any power-on RAM. In TRUE the goal byte keeps what it had
;   SECOND=1  the design's second program, section 4.2: (i) to (iv) below. It clears them as well
  .segment "HEADER"
  .byte "NES", $1A, 4, 0, $20, 0
  .res 8, 0
BUSY = $10      ; like Contra's $1B
IDX = $11       ; 0 to 3
TURN = $12      ; logic frames
RND   = $13
.ifdef SECOND
FLIP = $14      ; 0 or 1, turned over by the lag handler
PICK = $15      ; pointer, 2 bytes
STACKED = $0195 ; a counter in the stack page
.endif
SLOTS = $40     ; 4 bytes
GOAL = $44      ; the goal: is it 1?
  .segment "B0"
  .byte 0
  .segment "B1"
  .byte 1
  .res 15, $FF
sound:  lda #$0F        ; $8010, bank 1
        sta $4015
        sta $4010
        lda #$FE
        sta $4012
        lda #$01
        sta $4013
        lda #$1F
        sta $4015
        rts
  .segment "B2"
  .byte 2
  .res 15, $FF
game:   ldx IDX         ; $8010, bank 2
.ifdef SECOND
        lda FLIP        ; (i) the lag handler may change it between any two instructions
        sta $4011
        inc STACKED     ; (ii)
.endif
        lda #1
        sta SLOTS,x     ; the indexed store
        inx
        cpx #4
        bcc keep
        ldx #0
keep:   stx IDX
        inc TURN
.ifndef EVERY
        lda TURN
        and #1
        beq done
.endif
        lda #1
        sta $4016
        lda #0
        sta $4016
        lda $4016
        and #1
        beq done
        ldx #COARSE
        ldy #FINE
wait:   dey
        bne wait
        dex
        bne wait
done:   rts
  .segment "B3"
banks:  .byte 0, 1, 2, 3
reset:  sei
        cld
        ldx #$FF
        txs
        lda #0
        sta BUSY
        sta IDX
.if .defined(ANY) .or .defined(SECOND)
        ldx #4
clear:  sta SLOTS,x     ; and GOAL
        dex
        bpl clear
.endif
.ifdef SECOND
        sta FLIP
        sta STACKED
.endif
w1:     bit $2002
        bpl w1
w2:     bit $2002
        bpl w2
.ifdef PEEK
        ldy #3
        jsr setbank
        lda $BF00       ; bank 3, seen low
        sta IDX
.endif
        ldy #1
        jsr setbank
        lda #$80
        sta $2000
idle:   inc RND
        jmp idle
setbank:
        lda banks,y
        sta banks,y
        rts
nmi:    pha
        txa
        pha
        tya
        pha
        lda $2002
        ldy BUSY
        bne lag
        inc BUSY
        ldy #1
        jsr setbank
        jsr sound
        ldy #2
        jsr setbank
.ifdef SECOND
        jsr go          ; (iii)
        ldy #1
        jsr setbank     ; (iv) the lag handler meets bank 1 as well
.else
        jsr game
.endif
        lda #0
        sta BUSY
out:    pla             ; window $C051-$C056
        tay
        pla
        tax
        pla
        rti
lag:    lda $8000       ; the bank's number
        pha
.ifdef SECOND
        lda FLIP        ; (i)
        eor #1
        sta FLIP
.endif
        ldy #1
        jsr setbank
        jsr sound
        pla
        tay
        jsr setbank
        jmp out
.ifdef SECOND
go:     jsr pick        ; never comes back here
        .addr game
pick:   pla             ; the address of the byte before the pointer
        sta PICK
        pla
        sta PICK+1
        ldy #1
        lda (PICK),y
        tax
        iny
        lda (PICK),y
        stx PICK
        sta PICK+1
        jmp (PICK)
.endif
.ifdef PEEK
  .res $3F00-(*-banks), $FF
  .byte PEEK
.endif
  .segment "VEC"
  .addr nmi, reset, reset
