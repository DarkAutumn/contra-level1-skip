; Mini-Contra: a small game that has each of Contra's hard features once, for the checker and the generator to be tried on.
; ../README.md has the map from these features to Contra's own code, and the invariant in prose.
;
; Every name that is also in nes-contra-us/src means the same thing here, and every RAM cell lies at Contra's address.
;
;   BUG=1             the twin: one caller doesn't ask whether a free slot was found
;   BLIND_BUG=1       the blind test's bug: the player's index comes back from the wrong cell
;   BLIND_CORRECT=1   the blind test's other program: correct, though an index runs too far
;   EASY=1            the first version, without the three things that were added after review: see EASY below
;   COARSE=c FINE=f   Select held makes a frame longer by about 1280 (c-1) + 5 f cycles, so that handlers can be nested by buttons

; ---- RAM ------------------------------------------------------------------------------------------------------------------
; $00-$05 and $10, $11 are scratch
GAME_ROUTINE_INDEX     = $18    ; 0 title, 1 title waits, 2 demo, 3 new game, 4 play, 5 the end
FRAME_COUNTER          = $1a
NMI_CHECK              = $1b    ; the busy flag. Bit 7: the lag handler has to leave the sound alone
DEMO_MODE              = $1c
DEMO_LEVEL_END_FLAG    = $1f
GRAPHICS_BUFFER_OFFSET = $21
PLAYER_MODE            = $22    ; 0 one player, 1 two
GAME_OVER_DELAY_TIMER  = $29
DELAY_TIME_LOW_BYTE    = $2a
LEVEL_ROUTINE_INDEX    = $2c    ; 0 start, 1 play, 2 level over or game over, 3 the door is gone, 4 the last player died
CURRENT_LEVEL          = $30
P1_NUM_LIVES           = $32    ; 2 bytes
RANDOM_NUM             = $34
P1_GAME_OVER_STATUS    = $38
P2_GAME_OVER_STATUS    = $39
BOSS_DEFEATED_FLAG     = $3b
ENEMY_VAR_1            = $3c    ; 4 bytes: speed of a bullet or soldier, picture of a turret. In Contra $05B8, and other things lie here
DEMO_INPUT_VAL         = $5c
DEMO_INPUT_TBL_INDEX   = $5e
LEVEL_SCREEN_NUMBER    = $64
LEVEL_SCREEN_SCROLL_OFFSET = $65
SOLDIER_GENERATION_TIMER = $7a
ENEMY_CURRENT_SLOT     = $83
INVINCIBILITY_TIMER    = $ae    ; 2 bytes
CONTROLLER_STATE       = $f1    ; 2 bytes: A B Select Start Up Down Left Right, A in bit 7
CONTROLLER_STATE_DIFF  = $f5    ; 2 bytes: pressed since the last frame
PPUCTRL_SETTINGS       = $ff

; Page 1. The sound code has the cells up to $0155, one for each of two slots; the stack grows down towards $0196
SOUND_CMD_LENGTH       = $0100
SOUND_CODE             = $0106
SOUND_CMD_LOW_ADDR     = $0112
SOUND_CMD_HIGH_ADDR    = $0118
SOUND_CURRENT_SLOT     = $0120
INIT_SOUND_CODE        = $0122
SOUND_REPEAT_COUNT     = $0148
SOUND_LENGTH_MULTIPLIER = $0154
SOLDIER_GEN_SCREEN     = $0195
SCREEN_GEN_SOLDIERS    = $0196

PLAYER_X_POS           = $0334  ; 2 bytes, 0 to $80
ENEMY_X_POS            = $033e  ; 4 bytes, as the next four
PLAYER_BULLET_X_POS    = $03c8  ; 2 bytes, 0: no shot
ENEMY_ROUTINE          = $04b8  ; 0: the slot is free
ENEMY_TYPE             = $0528
ENEMY_ANIMATION_DELAY  = $0538
ENEMY_HP               = $0578  ; 0: shots pass through
CPU_GRAPHICS_BUFFER    = $0700
PREVIOUS_ROM_BANK      = $07ec  ; reset doesn't clear these two
PREVIOUS_ROM_BANK_1    = $07ed

PPUCTRL    = $2000
PPUMASK    = $2001
PPUSTATUS  = $2002
PPUSCROLL  = $2005
PPUADDR    = $2006
PPUDATA    = $2007

BANK_NUMBER = $8000

SOLDIER = 1                     ; types. 0 is a bullet, 2 a turret, 3 the door
SOUND_LEVEL = 1
SOUND_HIT   = 2
SOUND_SIREN = 3
SOUND_BOSS  = 4
LAST_SCREEN = 2

.segment "HEADER"
        .byte "NES", $1a, 4, 0, $21, 0
        .res 8, 0

; ---- Bank 0: what the enemies do, as Contra's bank 0 -----------------------------------------------------------------------
.segment "B0"
        .byte 0

; By type. Each pointer is that of the table less 2, since routine 0 is an empty slot.
enemy_routine_ptr_tbl:
        .addr moving_routine_ptr_tbl - 2, moving_routine_ptr_tbl - 2, turret_routine_ptr_tbl - 2, door_routine_ptr_tbl - 2

moving_routine_ptr_tbl:         ; bullets and soldiers
        .addr moving_routine_00, explosion_routine
turret_routine_ptr_tbl:
        .addr turret_routine_00, explosion_routine
door_routine_ptr_tbl:           ; the third is reached only when the door's HP come to 0
        .addr door_routine_00, door_routine_01, boss_defeated_routine, explosion_routine

moving_routine_00:
        lda ENEMY_X_POS,x
        sec
        sbc ENEMY_VAR_1,x
        sta ENEMY_X_POS,x
        bcs door_routine_01
remove_enemy:
        lda #0
        sta ENEMY_ROUTINE,x     ; type, HP and position stay
door_routine_01:
        rts

explosion_routine:
        dec ENEMY_ANIMATION_DELAY,x
        beq remove_enemy
        rts

; Turns, draws itself and shoots every second time. The carry of the aiming is kept on the stack while it draws.
turret_routine_00:
        dec ENEMY_ANIMATION_DELAY,x
        bne @exit
        lda #40
        sta ENEMY_ANIMATION_DELAY,x
        lda ENEMY_VAR_1,x
        eor #1
        sta ENEMY_VAR_1,x
        lsr                     ; carry: it aims at the player
        php
        lda ENEMY_VAR_1,x
        jsr update_nametable_supertile
        bcc @drawn
        plp
@exit:  rts
@drawn: plp
        bcc @exit
        jsr find_next_enemy_slot
.ifndef BUG
        bne @full               ; the twin goes on with X = $FF
.endif
        lda #0
        jsr initialize_enemy
@full:  ldx ENEMY_CURRENT_SLOT
        rts

door_routine_00:
        lda #SOUND_SIREN
        jsr play_sound
        jmp advance_enemy_routine

; ---- Bank 1: sound, as Contra's bank 1 -------------------------------------------------------------------------------------
.segment "B1"
        .byte 1

; Puts a sound into its slot. Runs with bit 7 of NMI_CHECK set, since between the two halves of the address no one may read it.
; A = sound code
init_sound_code_vars:
        sta INIT_SOUND_CODE
        asl
        adc INIT_SOUND_CODE
        tay                     ; 3 bytes each: slot, address
        ldx sound_table - 3,y
        lda sound_table - 2,y
        sta SOUND_CMD_LOW_ADDR,x
        lda sound_table - 1,y
        sta SOUND_CMD_HIGH_ADDR,x
        lda #1
        sta SOUND_CMD_LENGTH,x  ; the first command is due at once
        lda #0
        sta SOUND_REPEAT_COUNT,x
        lda INIT_SOUND_CODE
        sta SOUND_CODE,x
        rts

handle_sound_slots:
        ldx #1
@sound_slot_loop:
        stx SOUND_CURRENT_SLOT
        lda SOUND_CODE,x
        beq @next
        dec SOUND_CMD_LENGTH,x
        bne @next
        jsr load_sound_code_addr
@next:  dex
        bpl @sound_slot_loop
        rts

; Reads commands up to the next note, or to the end of the sound. X = slot, before and after
load_sound_code_addr:
        lda SOUND_CMD_LOW_ADDR,x
        sta $e0
        lda SOUND_CMD_HIGH_ADDR,x
        sta $e1
        ldy #0
read_sound_command:
        lda ($e0),y
        cmp #$c0
        bcs sound_command
        lsr                     ; a note: pitch and length
        lsr
        lsr
        lsr
        tax
        lda note_period_tbl,x
        sta $4002
        lda #$18
        sta $4003
        ldx SOUND_CURRENT_SLOT
        lda ($e0),y
        and #$0f
        sta $e4                 ; $E4 is a counter here
        lda #0
@calc_delay_loop:
        clc
        adc SOUND_LENGTH_MULTIPLIER,x
        dec $e4
        bpl @calc_delay_loop
        sta SOUND_CMD_LENGTH,x
        iny
        tya
        clc
        adc $e0
        sta SOUND_CMD_LOW_ADDR,x
        lda #0
        adc $e1
        sta SOUND_CMD_HIGH_ADDR,x
        rts

sound_command:
        and #$30
        lsr
        lsr
        lsr
        tax
        lda sound_cmd_ptr_tbl,x
        sta $e4                 ; and the low byte of a jump here
        lda sound_cmd_ptr_tbl + 1,x
        sta $e5
        ldx SOUND_CURRENT_SLOT
        lda ($e0),y
        and #$0f
        iny
        jmp ($00e4)

sound_cmd_ptr_tbl:
        .addr sound_cmd_routine_00, sound_cmd_routine_01, sound_cmd_routine_02, sound_cmd_routine_03

; $Cn: notes are n frames long, times their own length
sound_cmd_routine_00:
        sta SOUND_LENGTH_MULTIPLIER,x
        lda #$bf
        sta $4000
        bne read_sound_command

; $Dn: play sample n
sound_cmd_routine_01:
        asl
        tax
        lda #$0f
        sta $4015
        sta $4010
        lda dpcm_sample_data_tbl,x
        sta $4012
        lda dpcm_sample_data_tbl + 1,x
        sta $4013
        lda #$1f
        sta $4015
        ldx SOUND_CURRENT_SLOT
        jmp read_sound_command

; $E0, times, address: go there until it has been done that often
sound_cmd_routine_02:
        inc SOUND_REPEAT_COUNT,x
        lda SOUND_REPEAT_COUNT,x
        cmp ($e0),y
        beq @done
        iny
        lda ($e0),y
        sta SOUND_CMD_LOW_ADDR,x
        iny
        lda ($e0),y
        sta SOUND_CMD_HIGH_ADDR,x
        jmp load_sound_code_addr
@done:  lda #0
        sta SOUND_REPEAT_COUNT,x
        iny
        iny
        iny
        jmp read_sound_command

.ifdef EASY
; $F0: the end
sound_cmd_routine_03:
        lda #0
        sta SOUND_CODE,x
        rts
.else
; $F0: the end. $Fn: start sound n as well, with the same routine as the game. So the lag handler too comes to play_sound
sound_cmd_routine_03:
        tax
        bne @play_sound
        ldx SOUND_CURRENT_SLOT
        sta SOUND_CODE,x
        rts
@play_sound:
        sty $e6
        jsr play_sound
        ldx SOUND_CURRENT_SLOT
        ldy $e6
        jmp read_sound_command
.endif

note_period_tbl:
        .byte $fe, $e2, $d2, $bd, $a9, $9f, $8e, $7e, $70, $6a, $5e, $54
dpcm_sample_data_tbl:           ; address and length as $4012 and $4013 have them
        .byte $f0, 5, $f2, 3
sound_table:
        .byte 0
        .addr sound_1
        .byte 1
        .addr sound_2
        .byte 1
        .addr sound_3
        .byte 1
        .addr sound_4
sound_1:
        .byte $c7
sound_1_part:
.ifdef EASY
        .byte $d0, $00, $20, $40, $d1, $70, $41, $e0, 4
.else
        .byte $d0, $00, $20, $f0 | SOUND_HIT, $40, $d1, $70, $41, $e0, 4
.endif
        .addr sound_1_part
        .byte $51, $31, $13, $e0, 200
        .addr sound_1
        .byte $f0
sound_2:
        .byte $c1, $d1, $b1, $f0
sound_3:
        .byte $c4, $a0, $60, $e0, 6
        .addr sound_3
        .byte $f0
sound_4:
        .byte $c5, $d0, $81, $d1, $61, $43, $27, $f0

; ---- Bank 2: the level, as Contra's banks 2, 3 and 5 -----------------------------------------------------------------------
.segment "B2"
        .byte 2

; The enemy that belongs to a screen, once, and up to six soldiers for each. Its two counters lie in the stack page.
exe_soldier_generation:
        ldy LEVEL_SCREEN_NUMBER
        cpy SOLDIER_GEN_SCREEN
        beq @soldiers
        jsr find_next_enemy_slot
        bne @exit               ; all full: again in the next frame
        sty SOLDIER_GEN_SCREEN
        lda #0
        sta SCREEN_GEN_SOLDIERS
        lda level_1_enemies,y
        jmp initialize_enemy
@soldiers:
        dec SOLDIER_GENERATION_TIMER
        bpl @exit
        lda #80
        sta SOLDIER_GENERATION_TIMER
        lda SCREEN_GEN_SOLDIERS
        cmp #6
        bcs @exit
        jsr find_next_enemy_slot_1_to_0
        bne @exit
        inc SCREEN_GEN_SOLDIERS
        lda #SOLDIER
        jmp initialize_enemy
@exit:  rts

level_1_enemies:
        .byte SOLDIER, 2, 3     ; by screen

; The buttons of the demo, for player 1. Nobody plays for player 2. Each entry lasts 32 frames.
simulate_input_for_demo:
        lda CONTROLLER_STATE_DIFF
        and #$30
        bne @end_demo           ; Start or Select
        lda FRAME_COUNTER
        and #$1f
        bne @hold
        ldy DEMO_INPUT_TBL_INDEX
        lda demo_input_tbl,y
        bmi @end_demo
        sta DEMO_INPUT_VAL
        inc DEMO_INPUT_TBL_INDEX
@hold:  lda DEMO_INPUT_VAL
        sta CONTROLLER_STATE
        sta CONTROLLER_STATE_DIFF
        lda #0
        sta CONTROLLER_STATE + 1
        sta CONTROLLER_STATE_DIFF + 1
        rts
@end_demo:
        inc DEMO_LEVEL_END_FLAG
        rts

demo_input_tbl:                 ; ends in the second screen, long before the door
        .byte $01, $01, $41, $41, $01, $00, $41, $01, $02, $40, $41, $01, $41, $ff

supertile_data:                 ; 8 bytes each: direction, address in video RAM, 4 tiles, end
        .byte 1, $22, $9c, $40, $41, $42, $43, $ff
        .byte 1, $22, $9c, $44, $45, $46, $47, $ff

; ---- Bank 3, always mapped at $C000, as Contra's bank 7 --------------------------------------------------------------------
.segment "B3"
        .byte 3

prg_rom_banks:
        .byte 0, 1, 2, 3

reset_vector:
        cld
        sei
@wait_til_vblank:
        lda PPUSTATUS
        bpl @wait_til_vblank
@vertical_blank_entry:
        lda PPUSTATUS
        bpl @vertical_blank_entry
        lda #0
        sta GAME_ROUTINE_INDEX
stage_counts_from_here:         ; "the stage has ended" says nothing before this address was reached: RAM can hold anything at power-on
        sta PPUCTRL
        sta PPUMASK
        ldx #$ff
        txs
        lda #$01
        ldx #$01
        ldy #$bf
        jsr clear_memory        ; $0000-$01BF
        lda #$07
        ldx #$05
        ldy #$df
        jsr clear_memory        ; $0200-$07DF. What lies above keeps what it had, and so does the stack
        lda #$0f
        sta $4015
        lda #$c0
        sta $4017
        lda #$b0
        sta PPUCTRL_SETTINGS
        sta PPUCTRL             ; NMIs from here on
forever_loop:
        lda FRAME_COUNTER
        adc RANDOM_NUM
        sta RANDOM_NUM
        jmp forever_loop

nmi_start:
        php
        pha
        txa
        pha
        tya
        pha
        lda PPUSTATUS
        ldy NMI_CHECK
        bne handle_sounds_set_ppu_scroll_rti
        lda #0
        sta PPUCTRL             ; no NMIs until the draw list is empty
        sta PPUMASK
        lda #$02
        sta $4014
        jsr write_cpu_graphics_buffer_to_ppu
        lda #$1e
        sta PPUMASK
        jsr set_ppu_scroll
        inc NMI_CHECK
        ldy #1
        jsr load_bank_number
        jsr handle_sound_slots
        jsr load_controller_state
        jsr exe_game_routine
        ldy #1
        jsr load_bank_number
        jsr write_0_to_cpu_graphics_buffer
        lda #0
        sta NMI_CHECK
remove_registers_from_stack_and_rti:    ; an NMI in front of any of these seven starts a whole handler on top of this one
        pla
        tay
        pla
        tax
        pla
        plp
irq:    rti

; The frame before isn't done yet: only the sound, then back to it
handle_sounds_set_ppu_scroll_rti:
        lda BANK_NUMBER
        pha
        lda NMI_CHECK
        bmi @continue           ; it is just changing the sound
        ldy #1
        jsr set_rom_bank_to_y
        jsr handle_sound_slots
@continue:
        pla
        tay
        jsr set_rom_bank_to_y
        jsr set_ppu_scroll
        jmp remove_registers_from_stack_and_rti

set_ppu_scroll:
        lda PPUSTATUS
        lda LEVEL_SCREEN_SCROLL_OFFSET
        sta PPUSCROLL
        lda #0
        sta PPUSCROLL
        lda PPUCTRL_SETTINGS
        sta PPUCTRL
        rts

; Clears from page A, byte Y down to its start, and the X pages below
clear_memory:
        sta $01
        lda #0
        sta $00
@loop:  sta ($00),y
        dey
        cpy #$ff
        bne @loop
        dec $01
        dex
        bpl @loop
        rts

load_bank_number:
        lda BANK_NUMBER
        sta PREVIOUS_ROM_BANK
set_rom_bank_to_y:
        lda prg_rom_banks,y
        sta prg_rom_banks,y     ; the ROM drives the same value: no bus conflict
        rts
load_previous_bank:
        ldy PREVIOUS_ROM_BANK
        jmp set_rom_bank_to_y

; A = sound code. X is lost
play_sound:
        pha
        lda NMI_CHECK
        ora #$80
        sta NMI_CHECK
        lda BANK_NUMBER
        sta PREVIOUS_ROM_BANK_1
        ldy #1
        jsr set_rom_bank_to_y
        pla
        jsr init_sound_code_vars
        ldy PREVIOUS_ROM_BANK_1
        jsr set_rom_bank_to_y
        lda NMI_CHECK
        and #$7f
        sta NMI_CHECK
        rts

load_controller_state:
        ldx #1
        stx $4016
        dex
        stx $4016
        ldy #8
@button:
        lda $4016
        lsr
        rol $04
        lda $4017
        lsr
        rol $05
        dey
        bne @button
        ldx #1
@set_player_input:
        lda $04,x
        tay
        eor CONTROLLER_STATE,x
        and $04,x
        sta CONTROLLER_STATE_DIFF,x
        sty CONTROLLER_STATE,x
        dex
        bpl @set_player_input
.ifdef COARSE
        lda CONTROLLER_STATE
        and #$20
        beq @exit
        ldx #COARSE
        ldy #FINE
@wait:  dey
        bne @wait
        dex
        bne @wait
@exit:
.endif
        rts

; Jumps to routine A of the table behind the jsr, and never returns to it
run_routine_from_tbl_below:
        asl
        sty $03
        tay
        iny
        pla
        sta $00
        pla
        sta $01
        lda ($00),y
        sta $02
        iny
        lda ($00),y
        ldy $03
        sta $03
        jmp ($0002)

; ---- The draw list ---------------------------------------------------------------------------------------------------------
; Entries: 1 across or 2 down, address high, address low, tiles, $FF. A 0 in place of an entry ends the list.

write_0_to_cpu_graphics_buffer:
        lda #0
write_a_to_cpu_graphics_buffer:
        ldx GRAPHICS_BUFFER_OFFSET
write_to_700_offset:
        sta CPU_GRAPHICS_BUFFER,x
        inx
        stx GRAPHICS_BUFFER_OFFSET
vram_address_increment:         ; entries 1 and 2; what lies at 0 is this rts
        rts
        .byte $00, $04

; First writer, the tiles that scroll in. It doesn't look how full the list is.
load_column_of_tiles_to_cpu_buffer:
        lda #2
        jsr write_a_to_cpu_graphics_buffer
        lda #$21
        jsr write_to_700_offset
        lda LEVEL_SCREEN_SCROLL_OFFSET
        lsr
        lsr
        lsr
        jsr write_to_700_offset
        ldy #3
@tile:  lda level_1_column,y
        jsr write_to_700_offset
        dey
        bpl @tile
        lda #$ff
        bne write_to_700_offset

level_1_column:
        .byte $13, $12, $11, $10

; Second writer. A = picture. Carry set: no room, nothing drawn. X = the current slot afterwards
update_nametable_supertile:
        sta $10
        lda GRAPHICS_BUFFER_OFFSET
        cmp #$10
        bcs @exit
        ldy #2
        jsr load_bank_number    ; the pictures are in bank 2, the caller in bank 0
        lda $10
        asl
        asl
        asl
        tay
        ldx GRAPHICS_BUFFER_OFFSET
@byte:  lda supertile_data,y
        jsr write_to_700_offset
        iny
        cmp #$ff
        bne @byte
        ldx ENEMY_CURRENT_SLOT
        clc
        jmp load_previous_bank  ; keeps the carry
@exit:  rts

; Third writer. A = 2 times the text's number
write_text_palette_to_mem:
        tay
        lda short_text_pointer_table,y
        sta $00
        lda short_text_pointer_table + 1,y
        sta $01
        ldx GRAPHICS_BUFFER_OFFSET
        cpx #$20
        bcs @exit
        ldy #0
@char:  lda ($00),y
        jsr write_to_700_offset
        iny
        cmp #$ff
        bne @char
@exit:  rts

short_text_pointer_table:
        .addr text_title, text_game_over
text_title:
        .byte 1, $21, $8a, "MINI CONTRA", $ff
text_game_over:
        .byte 1, $21, $ca, "GAME OVER", $ff

; In the handler's head, with NMIs off. Reads on until it finds the 0
write_cpu_graphics_buffer_to_ppu:
        ldy #0
@entry: ldx CPU_GRAPHICS_BUFFER,y
        beq @reset_graphics_buffer
        lda PPUCTRL_SETTINGS
        and #$18
        ora vram_address_increment,x
        sta PPUCTRL
        iny
        lda CPU_GRAPHICS_BUFFER,y
        sta PPUADDR
        iny
        lda CPU_GRAPHICS_BUFFER,y
        sta PPUADDR
        iny
@tile:  lda CPU_GRAPHICS_BUFFER,y
        iny
        cmp #$ff
        beq @entry
        sta PPUDATA
        bne @tile
@reset_graphics_buffer:
        lda #0
        sta CPU_GRAPHICS_BUFFER
        sta GRAPHICS_BUFFER_OFFSET
.ifndef EASY
        lda PPUCTRL_SETTINGS
        sta PPUCTRL             ; NMIs on again, though NMI_CHECK is still 0
.endif
        rts

; ---- The game's states -----------------------------------------------------------------------------------------------------
exe_game_routine:
        inc FRAME_COUNTER
        lda GAME_ROUTINE_INDEX
        jsr run_routine_from_tbl_below
        .addr game_routine_00, game_routine_01, game_routine_02, game_routine_03, game_routine_04, game_routine_05

game_routine_00:
        lda #0
        jsr write_text_palette_to_mem
        lda #240
        sta DELAY_TIME_LOW_BYTE ; until the demo
        inc GAME_ROUTINE_INDEX
game_routine_05:                ; the end stays on
        rts

game_routine_01:
        lda CONTROLLER_STATE_DIFF
        and #$20
        beq @no_select
        lda PLAYER_MODE
        eor #1
        sta PLAYER_MODE
@no_select:
        lda CONTROLLER_STATE_DIFF
        and #$10
        bne @start
        dec DELAY_TIME_LOW_BYTE
        bne @exit
        lda #1
        jsr init_game           ; the demo
        inc GAME_ROUTINE_INDEX
@exit:  rts
@start: lda #3
        sta GAME_ROUTINE_INDEX
        rts

game_routine_03:
        lda #0
        jsr init_game
        inc GAME_ROUTINE_INDEX
        rts

game_routine_02:                ; the demo plays with the same code as everybody
        lda DEMO_LEVEL_END_FLAG
        bne to_title
        ldy #2
        jsr load_bank_number
        jsr simulate_input_for_demo
game_routine_04:
        lda LEVEL_ROUTINE_INDEX
        jsr run_routine_from_tbl_below
        .addr level_routine_00, level_routine_01, level_routine_02, level_routine_03, level_routine_04

to_title:
        lda #0
        sta GAME_ROUTINE_INDEX
        rts

; A = demo mode. Clears $28-$EF
init_game:
        sta DEMO_MODE
        lda #0
        sta FRAME_COUNTER
        sta DEMO_LEVEL_END_FLAG
        ldx #$28
@loop:  sta $00,x
        inx
        cpx #$f0
        bne @loop
        lda PLAYER_MODE
        tax
        eor #1
        sta P2_GAME_OVER_STATUS ; set if there is one player
        lda #2
@player:
        sta P1_NUM_LIVES,x
        dex
        bpl @player
        rts

level_routine_00:               ; starts the level
        lda #0
        sta PPUCTRL             ; NMIs off while it clears the picture
        sta PPUMASK
        lda PPUSTATUS
        lda #$20
        sta PPUADDR
        lda #0
        sta PPUADDR
        ldx #8
        tay
@picture:
        sta PPUDATA
        iny
        bne @picture
        dex
        bne @picture
        lda PPUCTRL_SETTINGS
        sta PPUCTRL             ; and on again. The next one comes in the loop below
        lda #$06
        ldx #$03
        ldy #$ff
        jsr clear_memory        ; $0300-$06FF: players, shots, slots
        sta BOSS_DEFEATED_FLAG
        sta LEVEL_SCREEN_NUMBER
        sta LEVEL_SCREEN_SCROLL_OFFSET
        lda #SOUND_LEVEL
        jsr play_sound
        inc LEVEL_ROUTINE_INDEX
        rts

level_routine_01:               ; play
        lda BOSS_DEFEATED_FLAG
        bne set_to_level_routine_03
        jsr run_players
        lda P1_GAME_OVER_STATUS
        and P2_GAME_OVER_STATUS
        bne init_game_over
run_level_enemy_logic:
        ldy #0
        jsr load_bank_number
        jsr exe_all_enemy_routine
        ldy #2
        jsr load_bank_number
        jmp exe_soldier_generation

init_game_over:
        lda #$60
        sta GAME_OVER_DELAY_TIMER
        lda #4
        bne set_a_as_current_level_routine
set_to_level_routine_03:
        lda #3
set_a_as_current_level_routine:
        sta LEVEL_ROUTINE_INDEX
level_routine_exit:
        rts

level_routine_03:               ; the boss is defeated
        jsr run_level_enemy_logic
        dec DELAY_TIME_LOW_BYTE
        bne level_routine_exit
        lda #2
        bne set_a_as_current_level_routine

level_routine_04:               ; the last player has died
        jsr run_level_enemy_logic
        dec GAME_OVER_DELAY_TIMER
        bne level_routine_exit
        lda #0
        sta BOSS_DEFEATED_FLAG  ; too late, if a shot has destroyed the door since
        lda #2
        bne set_a_as_current_level_routine

level_routine_02:               ; the end of the level or of the game, which only BOSS_DEFEATED_FLAG tells apart
        lda BOSS_DEFEATED_FLAG
        beq @game_over
        inc CURRENT_LEVEL
        lda DEMO_MODE
        bne @demo_over
        inc GAME_ROUTINE_INDEX  ; there is no second level
        rts
@game_over:
        lda DEMO_MODE
        bne @demo_over
        lda #2
        jsr write_text_palette_to_mem
        jmp to_title
@demo_over:
        inc DEMO_LEVEL_END_FLAG
        rts

; ---- Players ---------------------------------------------------------------------------------------------------------------
run_players:
        ldx #1
@player:
        stx $11                 ; the column writer needs X
        lda P1_GAME_OVER_STATUS,x
        bne @next
        lda INVINCIBILITY_TIMER,x
        beq @shot
        dec INVINCIBILITY_TIMER,x
@shot:  lda PLAYER_BULLET_X_POS,x
        beq @fire
        clc
        adc #8
        bcc @set_shot
        lda #0
        bcs @set_shot
@fire:  lda CONTROLLER_STATE_DIFF,x
        and #$40
        beq @move
        lda PLAYER_X_POS,x
@set_shot:
        sta PLAYER_BULLET_X_POS,x
@move:  lda CONTROLLER_STATE,x
        lsr
        bcc @not_right
        lda PLAYER_X_POS,x
        bmi @scroll
        inc PLAYER_X_POS,x
        bne @next
@scroll:                        ; in the middle: the screen moves instead, up to the door's
        lda LEVEL_SCREEN_NUMBER
        cmp #LAST_SCREEN
        beq @next
        inc LEVEL_SCREEN_SCROLL_OFFSET
        bne @column
        inc LEVEL_SCREEN_NUMBER
@column:
        lda LEVEL_SCREEN_SCROLL_OFFSET
.ifdef EASY
        and #7
.else
        and #6                  ; two columns in a row, so two players can bring both in one frame
.endif
        bne @next
        jsr load_column_of_tiles_to_cpu_buffer
        jmp @next
@not_right:
        lsr
        bcc @next
        lda PLAYER_X_POS,x
        beq @next
        dec PLAYER_X_POS,x
@next:  ldx $11
        dex
        bpl @player
        rts

; ---- Slots -----------------------------------------------------------------------------------------------------------------
; Bank 0 is mapped
exe_all_enemy_routine:
        ldx #3
@slot:  lda ENEMY_ROUTINE,x
        beq @next
        stx ENEMY_CURRENT_SLOT
        asl
        sta $04
        jsr exe_enemy_routine
        lda ENEMY_ROUTINE,x     ; it may have removed itself
        beq @next
        jsr check_collisions
@next:  dex
        bpl @slot
        rts

exe_enemy_routine:
        lda ENEMY_TYPE,x
        asl
        tay
        lda enemy_routine_ptr_tbl,y
        sta $02
        lda enemy_routine_ptr_tbl + 1,y
        sta $03
        ldy $04
        lda ($02),y
        sta $04
        iny
        lda ($02),y
        sta $05
        jmp ($0004)

; X = the slot, before and after
check_collisions:
        ldy #1
@player:
        lda P1_GAME_OVER_STATUS,y
        bne @next
        lda PLAYER_BULLET_X_POS,y
        beq @touch
        sec
        sbc ENEMY_X_POS,x
        cmp #8
        bcs @touch
        lda ENEMY_HP,x
        beq @touch
        lda #0
        sta PLAYER_BULLET_X_POS,y
.ifdef BLIND_CORRECT
        sty $10
        ldy ENEMY_TYPE,x        ; the door and the turret go on with this Y if they live
        dec ENEMY_HP,x
        bne @touch
.else
        dec ENEMY_HP,x
        bne @touch
        sty $10                 ; destroyed
        ldy ENEMY_TYPE,x
.endif
        lda enemy_destroyed_routine_tbl,y
        sta ENEMY_ROUTINE,x
        lda #SOUND_HIT
        jsr play_sound
        ldx ENEMY_CURRENT_SLOT
.ifdef BLIND_BUG
        ldy ENEMY_CURRENT_SLOT
.else
        ldy $10
.endif
@touch: lda INVINCIBILITY_TIMER,y
        bne @next
        lda CONTROLLER_STATE,y
        and #$04                ; nothing hits a player who lies down
        bne @next
        lda PLAYER_X_POS,y
        sec
        sbc ENEMY_X_POS,x
        cmp #8
        bcs @next
        lda #$60                ; the player dies
        sta INVINCIBILITY_TIMER,y
        lda P1_NUM_LIVES,y
        beq @last_life
        sbc #0                  ; 1, since the carry is clear
        sta P1_NUM_LIVES,y
        bpl @next
@last_life:
        lda #1
        sta P1_GAME_OVER_STATUS,y
@next:  dey
        bmi @exit
        jmp @player
@exit:  rts

; By type: hit points and ENEMY_VAR_1 at the start, and the routine that comes when the hit points are gone
enemy_hp_tbl:
        .byte 0, 1, 4, 8
enemy_var_1_tbl:
        .byte 3, 1, 0, 0
enemy_destroyed_routine_tbl:
        .byte 2, 2, 2, 3

; X = a free slot and Z set. If there is none: X = $FF and Z clear
find_next_enemy_slot_1_to_0:
        ldx #1                  ; soldiers leave the two upper slots alone
        bne find_next_enemy_slot_x_to_0
find_next_enemy_slot:
        ldx #3
find_next_enemy_slot_x_to_0:
        lda ENEMY_ROUTINE,x
        beq @exit
        dex
        bpl find_next_enemy_slot_x_to_0
@exit:  rts

; X = slot, A = type. Everybody comes in at the right
initialize_enemy:
        sta ENEMY_TYPE,x
        tay
        lda enemy_hp_tbl,y
        sta ENEMY_HP,x
        lda enemy_var_1_tbl,y
        sta ENEMY_VAR_1,x       ; zero page: with X = $FF this is $3B
        lda #$e0
        sta ENEMY_X_POS,x
        lda #16
        sta ENEMY_ANIMATION_DELAY,x
        lda #1
        sta ENEMY_ROUTINE,x
        rts

; The door is destroyed. The only store of anything but 0 to BOSS_DEFEATED_FLAG
boss_defeated_routine:
        lda #SOUND_BOSS
        jsr play_sound
        lda #$80
        sta DELAY_TIME_LOW_BYTE
        lda #1
        sta BOSS_DEFEATED_FLAG
advance_enemy_routine:
        ldx ENEMY_CURRENT_SLOT
        inc ENEMY_ROUTINE,x
        rts

.segment "DPCM"
        .res 81, $55            ; a sample's length is 16 n + 1
        .res 47, $ff
        .res 49, $33

.segment "VEC"
        .addr nmi_start, reset_vector, irq
