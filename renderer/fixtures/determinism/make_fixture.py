"""Writes game.json beside this file: the hand-written stand-in game data that
renderer/src/determinism_tests.rs runs the simulation on (nothing from BTD6).

Six tower kinds, each built on a different part of the simulation (straight shots, a ring, seeking
shots, a shell that bursts on contact, random crit rolls and spread, two weapons with a parallel
emission), two tiers on each path; a bloon chain from Red to a two-child Ceramic; six rounds; a
zigzag track inside the 300 x 232 map; the Powers' projectiles and a tower Power.

Run: python3 renderer/fixtures/determinism/make_fixture.py renderer/fixtures/determinism/game.json
"""
import json,sys
def proj(**k):
    p={"pierce":1,"radius":3,"damage":1,"immune":0,"speed":400,"lifespan":1.0}
    p.update(k);return p
def weapon(p,rate=0.9,emission=None,**k):
    w={"rate":round(rate*0.4,3),"emission":emission or {"kind":"Single"},"projectile":p,"crit":None}
    w.update(k);return w
def tier(rng,weapons,**k):
    t={"range":rng,"attacks":[{"range":rng,"camo":False,"weapons":weapons}]};t.update(k);return t
def tower(cost,rng,tiers):
    td={"cost":cost,"range":rng,"radius":6.0,"icon":""}
    ups=[]
    for path in range(3):
        for t in (0,1):
            ups.append({"name":f"U{path}{t}","cost":50*(t+1),"path":path,"tier":t})
    return td,{"tiers":tiers,"upgrades":ups}
towers={};tiers={}
def add(name,cost,rng,base,up1,up2,up3):
    tt={"000":base,"100":up1,"200":up1,"010":up2,"020":up2,"001":up3,"002":up3,
        "110":up1,"101":up1,"011":up2,"210":up1,"201":up1,"120":up2,"021":up2,"102":up3,"012":up3}
    td,tr=tower(cost,rng,tt);towers[name]=td;tiers[name]=tr
# Straight darts.
add("Dart",200,32,tier(32,[weapon(proj(pierce=2))]),
    tier(36,[weapon(proj(pierce=3))]),tier(32,[weapon(proj(pierce=2,damage=2),rate=0.6)]),tier(40,[weapon(proj(pierce=2),rate=0.5)]))
# A ring of eight.
ring={"kind":"Arc","count":8,"angle":360.0}
add("Tack",280,24,tier(24,[weapon(proj(speed=300,lifespan=0.2),rate=1.4,emission=ring)]),
    tier(24,[weapon(proj(speed=300,lifespan=0.2,pierce=2),rate=1.2,emission=ring)]),
    tier(28,[weapon(proj(speed=300,lifespan=0.25),rate=1.1,emission={"kind":"Arc","count":12,"angle":360.0})]),
    tier(24,[weapon(proj(speed=300,lifespan=0.2,damage=2),rate=1.4,emission=ring)]))
# Seeking shots.
seek={"distance":999,"turn_rate":720,"max_angle":180,"new_targets":True}
add("Seeker",350,40,tier(40,[weapon(proj(speed=250,lifespan=2.0,seek=seek))]),
    tier(44,[weapon(proj(speed=250,lifespan=2.0,seek=seek,pierce=2))]),
    tier(40,[weapon(proj(speed=300,lifespan=2.0,seek=seek),rate=0.7)]),
    tier(40,[weapon(proj(speed=250,lifespan=2.0,seek=seek,damage=2))]))
# A shell that bursts into a ring on contact.
burst={"projectile":proj(pierce=4,speed=200,lifespan=0.15),"emission":{"kind":"Arc","count":6,"angle":360.0}}
add("Bomb",500,36,tier(36,[weapon(proj(speed=300,on_contact=[burst]),rate=1.5)]),
    tier(40,[weapon(proj(speed=300,on_contact=[burst]),rate=1.2)]),
    tier(36,[weapon(proj(speed=300,on_contact=[burst,burst]),rate=1.5)]),
    tier(36,[weapon(proj(speed=300,damage=2,on_contact=[burst]),rate=1.5)]))
# Random draws: a crit roll and a random spread.
crit={"damage":5,"lower":3,"upper":6}
add("Gambler",400,34,tier(34,[weapon(proj(),rate=0.8,crit=crit)]),
    tier(34,[weapon(proj(pierce=2),rate=0.8,crit=crit)]),
    tier(34,[weapon(proj(),rate=0.8,crit=crit,emission={"kind":"Single","random_angle":30.0})]),
    tier(34,[weapon(proj(),rate=0.6,crit={"damage":8,"lower":2,"upper":4})]))
# Two weapons on one attack, one aimed in parallel.
add("Twin",450,30,tier(30,[weapon(proj()),weapon(proj(),rate=1.2,emission={"kind":"Parallel","count":2,"spread":8.0})]),
    tier(34,[weapon(proj(pierce=2)),weapon(proj(),rate=1.2,emission={"kind":"Parallel","count":2,"spread":8.0})]),
    tier(30,[weapon(proj(),rate=0.7),weapon(proj(),rate=1.0,emission={"kind":"Parallel","count":3,"spread":8.0})]),
    tier(30,[weapon(proj(damage=2)),weapon(proj(),rate=1.2,emission={"kind":"Parallel","count":2,"spread":8.0})]))
chain=["Red","Blue","Green","Yellow","Pink","Ceramic"]
bloons={}
for i,n in enumerate(chain):
    bloons[n]={"speed":35+5*i,"maxHealth":8 if n=="Ceramic" else 1,"radius":4.0,"leakDamage":i+1,
               "children":[] if i==0 else [chain[i-1]]*(2 if n=="Ceramic" else 1),"sprite":None}
def grp(b,c,s,d): return {"bloon":b,"count":c*3,"start":s,"duration":d}
rounds=[[grp("Red",20,0,4)],[grp("Red",10,0,4),grp("Blue",8,2,6)],[grp("Green",10,0,6),grp("Blue",10,1,5)],
        [grp("Yellow",8,0,6),grp("Pink",4,3,4)],[grp("Ceramic",3,0,4),grp("Pink",8,1,6)],[grp("Ceramic",6,0,6)]]
path=[[-158,-20],[-90,-20],[-90,-80],[-20,-80],[-20,70],[50,70],[50,-40],[110,-40],[110,60],[158,60]]
d={"start":{"cash":60000,"lives":1000},"bloons":bloons,"towers":towers,"tower_tiers":tiers,"rounds":rounds,
   "bloon_mutator_data":{},"map":{"areas":[],"path":path},
   "shop":[{"id":k,"cost":v["cost"],"set":1,"hero":False,"icon":None} for k,v in towers.items()],
   "power_projectiles":{"RoadSpikes":proj(pierce=10,speed=0,lifespan=30.0,radius=6)},
   "power_towers":{"FixtureTotem":{"name":"FixtureTotem","tower":{"cost":0,"range":30,"radius":6.0,"icon":""},
       "tiers":{"tiers":{"000":tier(30,[weapon(proj(),rate=1.0,emission={"kind":"Arc","count":4,"angle":360.0})])},"upgrades":[]}}}}
json.dump(d,open(sys.argv[1],"w"),indent=1)
