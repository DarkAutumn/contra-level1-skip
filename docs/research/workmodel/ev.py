# Costs of columns, attributes, palettes, spawns; the heaviest frames (1.1, 3.3), after gather.py: python3 ev.py
from m import TRACES
import pickle
rec=[r for r in pickle.load(open(TRACES+'/rec.pkl','rb')) if r['lr'] in(4,8)]
def rng(k,f=lambda r:True): v=sorted(r['incl'].get(k,0) for r in rec if f(r)); return v[0],v[len(v)//2],v[-1],len(v)
for k in('load_column_of_tiles_to_cpu_buffer','write_col_attribute_to_cpu_memory','load_palettes_color_to_cpu','write_palette_colors_to_ppu','write_cpu_graphics_buffer_to_ppu','load_supertiles_screen_indexes','bullet_collision_logic','play_sound','gen_soldier_find_pos','generate_soldier','update_nametable_supertile','initialize_enemy','bullet_generation','kill_player'):
    v=sorted((r['incl'][k]) for r in rec if r['calls'].get(k)); 
    if v: print(k,len(v),v[0],v[len(v)//2],v[-1],'calls max',max(r['calls'].get(k,0) for r in rec))
for lo in(0,81,121): pass
print(sorted({r['incl']['load_bank_3_handle_scroll'] for r in rec}))
print(sorted({r['incl']['write_cpu_graphics_buffer_to_ppu'] for r in rec}))
import collections
print(collections.Counter(r['incl']['load_bank_2_exe_soldier_generation'] for r in rec).most_common(12), max(r['incl']['load_bank_2_exe_soldier_generation'] for r in rec))
print('top 8 frames'); 
for r in sorted(rec,key=lambda r:-r['tot'])[:8]: print(r['name'],r['f'],r['tot'],len(r['E']),r['nb'],[r['incl'][k] for k in('handle_sound_slots','handle_invincibility_and_weapon_strength','load_bank_6_run_player_bullet_routines','load_bank_0_exe_all_enemy_routine','draw_sprites')],r['lags'])
