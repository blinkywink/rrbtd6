"""A home pop-up's PlayInteractableEffect: the particle effect its click spawns (shared by
export_home_buttons.py, the Interactive group, and export_home_interactions.py, the Seasonal one).

PlayInteractableEffect.OnInteract / Update (VERIFIED-DECOMP @0x180be2660 / @0x180be26c0): `delay`
seconds after the click it instantiates `effect` (identity rotation), moves it to the position of
`effectLocationMarker` (left at its own transform's when there is none) and plays its
ParticleSystem; a click before `clip`'s length has passed starts nothing new."""
import zlib


def is_click_effect(settings):
    return all(k in settings for k in ('effect', 'effectLocationMarker', 'delay', 'clip')) and settings.get('m_Enabled', 1)


def click_effect(env, af, settings, tr_pid, em, aa, ep, exported):
    """dict(name, delay, position) of one PlayInteractableEffect on the GameObject of transform
    `tr_pid`; exports the effect under effects/<name> once (`exported`: names done)."""
    s = settings
    effect = em.resolve(af, s['effect'])
    name = effect.read_typetree()['m_Name']
    marker = s['effectLocationMarker']['m_PathID'] or tr_pid
    if af.objects[marker].type.name == 'GameObject':
        mg = af.objects[marker].read_typetree()
        marker = next(x['component']['m_PathID'] for x in mg['m_Component'] if af.objects[x['component']['m_PathID']].type.name == 'Transform')
    # Evaluate the animated marker at its source event time, not its bind pose.
    pose = aa.Clip(em.resolve(af, s['clip']).read_typetree()).pose(s['delay'])
    chain = [];tid = marker
    while tid:
        chain.append(tid)
        if tid == tr_pid:break
        tid = af.objects[tid].read_typetree()['m_Father']['m_PathID']
    matrix = em.world_matrix(af, af.objects[tr_pid].read_typetree()['m_Father']['m_PathID'])
    relative = []
    for tid in reversed(chain):
        t = af.objects[tid].read_typetree()
        if tid != tr_pid:relative.append(af.objects[t['m_GameObject']['m_PathID']].read_typetree()['m_Name'])
        p = pose.get(zlib.crc32('/'.join(relative).encode()), {})
        position = p.get(1, [t['m_LocalPosition'][a] for a in 'xyz'])
        rotation = p.get(2, [t['m_LocalRotation'][a] for a in 'xyzw'])
        if 4 in p:rotation = aa.euler_quat(p[4])
        scale = p.get(3, [t['m_LocalScale'][a] for a in 'xyz'])
        matrix = matrix @ aa.trs_mat(position, rotation, scale)
    pos = (matrix if tr_pid in chain else em.world_matrix(af, marker))[:3, 3].tolist()
    if name not in exported:
        # (The effect's own bundle's env: the Fireworks firecrackers' spark lives outside the scene's.)
        ep.export_root(getattr(effect.assets_file, 'environment', None) or env, effect.read(), name)
        exported.add(name)
    return dict(name=name, delay=s['delay'], position=pos)
