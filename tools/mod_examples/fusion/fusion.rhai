// Tower Fusion: the Fuse button and what happens around it. What a fusion does to a tower is the
// game's own work (`fusion` in mod.py, mods/README.md "Tower fusion"); this picks the two towers.
//
// - Fuse (the button at the bottom left, or the key left of 1): pick the tower to keep, then the
//   one it absorbs. Before the second click a panel says what it would gain. Right click, Escape
//   or Fuse again puts it away.
// - Each player waits 30 seconds between two fusions.
// - From round 31 every fusion made so far brings extra bloons each round: none made, none sent.
// (Hooks see only their arguments and `this`, so settings are functions.)
// `p` below is a player: 0, or the co-op slot. `this.p` keeps, for each: stage (0 idle, 1 picking the
// tower to keep, 2 the one to absorb), base and hover (tower ids), want (a base just sent off to
// fuse), ready and till (ticks: the wait's end, the note's end), shown (seconds on the button).
fn wait_ticks() { 30 * 60 }
fn hard_from() { 30 }
fn keep_color() { "#ffd75e" }
fn give_color() { "#7be0ff" }

fn key(p) { `${p}` }
fn fresh() { #{stage: 0, base: 0, hover: 0, want: 0, ready: 0, shown: -1, till: 0} }
fn me(p) {
    if this.p == () { this.p = #{}; this.made = 0; }
    if !this.p.contains(key(p)) { this.p[key(p)] = fresh(); }
    this.p[key(p)]
}

fn rect(ax, ay, x, y, w, h) {
    #{anchor_min: [ax, ay], anchor_max: [ax, ay], pos: [x, y], size: [w, h], pivot: [0.5, 0.5], scale: [1.0, 1.0], rot_z: 0.0}
}
fn label(name, text, y, w, h, size, color) {
    #{name: name, active: true, rect: rect(0.5, 0.5, 0.0, y, w, h),
      comps: [#{type: "TextMeshProUGUI", enabled: true, m_text: text, m_fontSize: size, m_enableAutoSizing: true,
                m_fontSizeMin: 20.0, m_fontSizeMax: size, color: color}], children: []}
}
fn white() { [1.0, 1.0, 1.0, 1.0] }

fn seconds(ready, tick) { if ready > tick { (ready - tick + 59) / 60 } else { 0 } }

// The button over the ability bar: ready, picking, or counting down.
fn button(p, tick) {
    let s = this.me(p);
    let left = seconds(s.ready, tick);
    let text = if s.stage > 0 { "Cancel" } else if left > 0 { `${left}` } else { "Fuse" };
    let tint = if left > 0 && s.stage == 0 { [0.55, 0.55, 0.55, 1.0] } else { white() };
    #{op: "ui", widget: #{id: `fuse${p}`, player: p, actions: #{"": "fuse"},
      tree: #{name: "Fuse", active: true, rect: rect(0.0, 0.0, 150.0, 430.0, 200.0, 200.0),
        comps: [#{type: "Image", enabled: true, sprite: if s.stage > 0 { "RedBtnSquare" } else { "BlueBtnSquare" }, color: tint}, #{type: "Button", enabled: true}],
        children: [
            #{name: "Icon", active: true, rect: rect(0.5, 0.5, 0.0, 14.0, 150.0, 150.0),
              comps: [#{type: "Image", enabled: true, sprite: "mod:fusion/icons/fuse.png", color: tint}], children: []},
            label("Text", text, -72.0, 190.0, 64.0, 52.0, white())]}}}
}
// The panel at the top while picking, and what just happened for a few seconds.
fn panel(p, title, lines) {
    let h = 110.0 + 56.0 * lines.len().to_float();
    let kids = [label("Title", title, h / 2.0 - 58.0, 1040.0, 80.0, 58.0, white())];
    let y = h / 2.0 - 124.0;
    let i = 0;
    for l in lines {
        kids.push(label(`Line${i}`, l, y, 1040.0, 54.0, 42.0, [0.8, 0.94, 1.0, 1.0]));
        y -= 56.0;
        i += 1;
    }
    #{op: "ui", widget: #{id: `info${p}`, player: p,
      tree: #{name: "Info", active: true, rect: rect(0.5, 1.0, 0.0, -230.0 - h / 2.0, 1100.0, h),
        comps: [#{type: "Image", enabled: true, sprite: "SmallSquareWhiteRound", m_Type: 1, color: [0.035, 0.09, 0.19, 0.92]}], children: kids}}}
}
fn close(p) { #{op: "remove_ui", id: `info${p}`} }
fn say(p, tick, text) {
    let s = this.me(p);
    s.till = tick + 240;
    this.p[key(p)] = s;
    panel(p, text, [])
}
fn pick(p, tag, prompt) { #{op: "pick_map", tag: tag, prompt: prompt, player: p} }

// Puts the picking away.
fn stop(p) {
    let s = this.me(p);
    if s.base != 0 { hide(tower_ref(s.base)); }
    if s.hover != 0 { hide(tower_ref(s.hover)); }
    s.stage = 0; s.base = 0; s.hover = 0;
    this.p[key(p)] = s;
}
fn cancel(p, tick) {
    if this.me(p).stage == 0 { return []; }
    this.stop(p);
    [#{op: "cancel_pick", player: p}, close(p), this.button(p, tick)]
}

fn start(p, tick) {
    let s = this.me(p);
    if s.stage > 0 { return this.cancel(p, tick); }
    if s.ready > tick { return []; }
    s.stage = 1; s.till = 0; s.want = 0;
    this.p[key(p)] = s;
    [pick(p, "keep", "Pick the tower to keep"), panel(p, "Pick the tower to keep", ["Then pick the one it absorbs"]), this.button(p, tick)]
}
fn fuse(ctx) { this.start(ctx.player, ctx.tick) }
fn on_key(ctx) {
    let e = ctx.event;
    if e.action != "down" { return []; }
    if e.key == "Grave" { return this.start(e.player, ctx.tick); }
    if e.key == "Escape" { return this.cancel(e.player, ctx.tick); }
    []
}

// The player's own tower under a point: its id, or 0.
fn tower_at(p, x, y) {
    let found = query(#{kind: "tower", circle: [x, y, 9.0], limit: 1});
    if found == () || found.len() == 0 { return 0; }
    if get(found[0], "tower.player") != p { 0 } else { ref_id(found[0]) }
}
// What `base` would gain from `other`, or why it can't.
fn preview(p, base, other) {
    let f = fusion_preview(base, other);
    if f == () || !f.ok { return panel(p, if f == () { "Pick the tower to absorb" } else { f.why }, []); }
    let lines = [`It becomes: ${if f.name == () { f.base + " + " + f.absorb } else { f.name }}`];
    let n = f.gains.len();
    for g in f.gains { if lines.len() < 8 || n == 8 { lines.push(g); } }
    if n > 8 { lines.push(`and ${n - 7} more`); }
    panel(p, `${f.base} absorbs ${f.absorb}`, lines)
}
fn on_mouse(ctx) {
    let e = ctx.event;
    let p = e.player;
    if e.action == "down" && e.button == "right" { return this.cancel(p, ctx.tick); }
    if e.action != "move" { return []; }
    let s = this.me(p);
    if s.stage == 0 { return []; }
    let at = if e.over_map { tower_at(p, e.x, e.y) } else { 0 };
    if at == s.base { at = 0; }
    if at == s.hover { return []; }
    if s.hover != 0 { hide(tower_ref(s.hover)); }
    if at != 0 { show(tower_ref(at), #{effect: "ring", color: if s.stage == 1 { keep_color() } else { give_color() }}); }
    s.hover = at;
    this.p[key(p)] = s;
    if s.stage < 2 { return []; }
    [if at == 0 { panel(p, "Pick the tower to absorb", []) } else { preview(p, s.base, at) }]
}

fn on_map_pick(ctx) {
    let e = ctx.event;
    let p = e.player;
    let s = this.me(p);
    if s.stage == 0 { return []; }
    let at = tower_at(p, e.x, e.y);
    if e.tag == "keep" {
        if at == 0 { return [pick(p, "keep", "Pick the tower to keep"), panel(p, "None of your towers there", ["Pick the tower to keep"])]; }
        if s.hover != 0 { hide(tower_ref(s.hover)); }
        show(tower_ref(at), #{effect: "ring", color: keep_color()});
        s.stage = 2; s.base = at; s.hover = 0;
        this.p[key(p)] = s;
        return [pick(p, "absorb", "Pick the tower to absorb"), panel(p, "Pick the tower to absorb", [])];
    }
    let f = if at == 0 { () } else { fusion_preview(s.base, at) };
    if f == () || !f.ok {
        return [pick(p, "absorb", "Pick the tower to absorb"), panel(p, if f == () { "None of your towers there" } else { f.why }, ["Pick the tower to absorb"])];
    }
    let base = s.base;
    this.stop(p);
    s = this.me(p);
    s.want = base;
    this.p[key(p)] = s;
    [#{op: "fuse_towers", base: base, absorb: at, player: p}, close(p), this.button(p, ctx.tick)]
}

fn on_match_start(ctx) {
    this.p = #{};
    this.made = 0;
    let out = [];
    for p in players() { out.push(this.button(p, ctx.tick)); }
    out
}

// A fusion that was asked for: once it began the wait starts, and once it ended this says what came out.
fn follow(ctx, p) {
    let s = this.me(p);
    if s.want == 0 { return []; }
    let f = fusion_of(s.want);
    if f != () && f.merging {
        if s.ready > ctx.tick { return []; }
        s.ready = ctx.tick + wait_ticks();
        this.made += 1;
        this.p[key(p)] = s;
        return [];
    }
    let id = s.want;
    s.want = 0;
    this.p[key(p)] = s;
    if f == () || s.ready <= ctx.tick { return [this.say(p, ctx.tick, "Those can't be fused")]; }
    let name = f.name;
    if name == () { name = f.tower + " absorbed " + f.parts[f.parts.len() - 1].title; }
    float_text(tower_ref(id), name, "#ffffff");
    [this.say(p, ctx.tick, name)]
}
// Takes an old note down and moves the countdown.
fn refresh(ctx, p) {
    let out = [];
    let s = this.me(p);
    if s.till != 0 && s.till <= ctx.tick {
        if s.stage == 0 { out.push(close(p)); }
        s.till = 0;
    }
    let left = seconds(s.ready, ctx.tick);
    let changed = left != s.shown;
    s.shown = left;
    this.p[key(p)] = s;
    if changed { out.push(this.button(p, ctx.tick)); }
    out
}
fn on_tick(ctx) {
    let out = [];
    for p in players() {
        out += this.follow(ctx, p);
        out += this.refresh(ctx, p);
    }
    out
}

// The late rounds answer the fusions: the more were made, the more comes.
fn extra(round, made) {
    if made <= 0 || round <= hard_from() { return (); }
    let late = round - hard_from();
    if round < 40 { return ["Ceramic", 2 + 2 * made, false]; }
    if round < 60 { return ["Moab", 1 + made / 2, round >= 50]; }
    if round < 80 { return ["Bfb", 1 + made / 2, round >= 70]; }
    if round < 100 { return ["Zomg", 1 + made / 3, round >= 90]; }
    ["Bad", 1 + made / 6 + (late - 70) / 15, round >= 110]
}
fn on_round_start(ctx) {
    if this.made == () { return []; }
    let x = extra(ctx.round + 1, this.made);
    if x == () { return []; }
    [#{op: "spawn", name: x[0], count: min(x[1], 60), spacing: 0.8, fortified: x[2]}]
}
