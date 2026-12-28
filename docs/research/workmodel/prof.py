# Cost of the stages and of single routines over 100 frames; its list of stages is used by an.py: python3 prof.py
import sys
from m import *
S=['clear_ppu','write_palette_colors_to_ppu','write_cpu_graphics_buffer_to_ppu','set_ppu_addr_to_nametables','handle_sound_slots','load_controller_state','exe_game_routine','set_frame_scroll_draw_player_bullets','handle_invincibility_and_weapon_strength','load_bank_6_run_player_bullet_routines','load_bank_3_handle_scroll','load_bank_0_exe_all_enemy_routine','exe_enemy_routine','check_players_collision','bullet_enemy_collision_test','load_bank_2_load_screen_enemy_data','load_bank_2_exe_soldier_generation','load_palette_indexes','load_bank_2_alternate_tile_loading','draw_sprites','LAG','check_for_pause']
def run(name,frames,rows):
    P,T=load(name)
    for f in frames:
        if f>=len(P): break
        r=T(f-1)
        if r[0x1b]: continue
        m=M(r,P[f],1); m.frame(); rows.append((name,f,m,r))
if __name__=='__main__':
    rows=[]
    for n,fr in (('h-start',range(900,2500,53)),('h-bridge',range(1700,2400,31)),('h-screen3',range(1800,2900,43)),('h-spread8',range(3000,4300,53)),('h-wall',range(4000,5300,53))): run(n,fr,rows)
    print(len(rows)); tot=[m.total for _,_,m,_ in rows]
    print('total',min(tot),sorted(tot)[len(tot)//2],max(tot))
    for k in S:
        v=sorted(m.incl[k] for _,_,m,_ in rows); c=sorted(m.calls[k] for _,_,m,_ in rows)
        print(f'{k:45s} min {v[0]:6d} med {v[len(v)//2]:6d} max {v[-1]:6d}  calls {c[0]}-{c[-1]}')
    cnt=collections.Counter()
    for _,_,m,_ in rows: cnt.update(m.self)
    s=sum(cnt.values())
    for k,v in cnt.most_common(45): print(f'  self {k:45s} {v/len(rows):8.0f} {100*v/s:5.1f}%')
