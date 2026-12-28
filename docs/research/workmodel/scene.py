# Made-up scenes of soldiers and bullets (3.1): python3 scene.py
from lab import *
def scene(sold=0,bul=0,w=0,y=100,ebul=0,rout=3,src=640,by=60,extra=()):
    r=base(src,w=(w,w))
    for x in(0,1): setp(r,x,NEW_LIFE_INVINCIBILITY_TIMER=200)
    e=0
    def put(s,t,ro,x,yy,spr,sw,sc,hp=1,at=0,**k):
        for n,v in dict(ENEMY_TYPE=t,ENEMY_ROUTINE=ro,ENEMY_X_POS=x,ENEMY_Y_POS=yy,ENEMY_SPRITES=spr,ENEMY_STATE_WIDTH=sw,ENEMY_SCORE_COLLISION=sc,ENEMY_HP=hp,ENEMY_ATTRIBUTES=at,**k).items(): r[RA(n)+s]=v
    for i in range(sold): put(i,5,3,200-10*i,y,0x3b,0,0x10,1,0,ENEMY_X_VELOCITY_FAST=0xff,ENEMY_ANIMATION_DELAY=0x80)
    for i in range(ebul): put(15-i,1,2,40+12*i,150,7,0x80,0x01)
    for i in range(bul):
        for n,v in dict(PLAYER_BULLET_SLOT=1+w,PLAYER_BULLET_SPRITE_CODE=0x1e,PLAYER_BULLET_ROUTINE=1,PLAYER_BULLET_X_POS=60+8*i,PLAYER_BULLET_Y_POS=by,PLAYER_BULLET_AIM_DIR=2,PLAYER_BULLET_X_VEL_FAST=3,PLAYER_BULLET_OWNER=i//8).items(): r[RA(n)+i]=v
    return r
def t(**k): m=cost(scene(**k),(0,0)); return m
if __name__=='__main__':
    S_=['draw_sprites','exe_enemy_routine','check_players_collision','bullet_enemy_collision_test','load_bank_6_run_player_bullet_routines','handle_sound_slots']
    for k in ({},dict(sold=1),dict(sold=2),dict(sold=4),dict(sold=7),dict(bul=1),dict(bul=8),dict(bul=16),dict(bul=16,w=3),dict(bul=8,sold=7),dict(bul=16,sold=1),dict(bul=16,sold=4),dict(bul=16,sold=7),dict(bul=16,sold=7,ebul=4),dict(bul=16,sold=7,ebul=9),dict(bul=16,sold=7,ebul=9,w=3),dict(bul=16,sold=7,by=95)):
        m=t(**k); print(k,m.total,{a[:18]:m.incl[a] for a in S_},'free OAM',m.r[7])
