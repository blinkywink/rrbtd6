// Versus Lanes: two players, a lane each, in a private co-op room (play it on its map, Twin Lanes,
// or on Infernal: track 0 is the top lane, track 1 the bottom one). The Rust twin is src/lib.rs.
//
// - Native rounds never start (before_round_start cancels them): a wave goes down every lane
//   every 20 seconds, harder each time.
// - Each player gets income every 6 seconds (their "eco"); sending bloons to the other lanes
//   costs cash and raises it. The send panel is each player's own (widget `player`).
// - Lives are the mod's: a leak costs that lane's player, not the shared lives (before_leak
//   cancels it). At 0 the match ends (end_match); a player leaving hands the others the win.
// - Towers shoot only at their own lane (before_fire skip) and go only on their own side
//   (before_place).

// (Hooks see only their arguments and `this`: settings are functions.)
fn start_lives() { 100 }
fn start_eco() { 60 }
fn eco_every() { 6 }      // on_tick calls (tick_interval 60: one a second)
fn wave_every() { 20 }

// The panel is anchored to the screen's left edge (`ax` 0), what is in it to its centre (0.5).
fn rect(x, y, w, h, ax) {
    #{anchor_min: [ax, 0.5], anchor_max: [ax, 0.5], pos: [x, y], size: [w, h], pivot: [0.5, 0.5], scale: [1.0, 1.0], rot_z: 0.0}
}
fn label(name, text, y) {
    #{name: name, active: true, rect: rect(0.0, y, 640.0, 90.0, 0.5),
      comps: [#{type: "TextMeshProUGUI", enabled: true, m_text: text, m_fontSize: 52.0, color: [1.0, 1.0, 1.0, 1.0]}], children: []}
}
fn button(name, text, y) {
    let b = #{name: name, active: true, rect: rect(0.0, y, 600.0, 130.0, 0.5),
      comps: [#{type: "Image", enabled: true, sprite: "GreenBtnLong", m_Type: 1, color: [1.0, 1.0, 1.0, 1.0]}, #{type: "Button", enabled: true}],
      children: []};
    b.children.push(label("Caption", text, 0.0));
    b
}
// What a player can send: [button, bloon, count, cost, eco gained].
fn sends() { [["Red", "Red", 8, 25, 1], ["Green", "Green", 6, 60, 3], ["Pink", "Pink", 6, 150, 7]] }

fn key(p) { `${p}` }
// The lane (track) of player `p`: the players in slot order take tracks 0, 1, ...
fn track_of(p) { if this.lane.contains(key(p)) { this.lane[key(p)] } else { -1 } }
fn panel(p) {
    let kids = [label("Eco", `Eco: $${this.eco[key(p)]} every 6 s`, 300.0)];
    let foes = "";
    for q in this.players { if q != p { foes += ` ${this.lives[key(q)]}`; } }
    kids.push(label("Lives", `Lives: ${this.lives[key(p)]}  Foe:${foes}`, 210.0));
    let y = 80.0;
    for s in sends() {
        kids.push(button(s[0], `${s[2]} ${s[1]}: $${s[3]}`, y));
        y -= 150.0;
    }
    #{op: "ui", widget: #{id: `send${p}`, player: p,
        tree: #{name: "Send", active: true, rect: rect(380.0, 0.0, 700.0, 900.0, 0.0),
            comps: [#{type: "Image", enabled: true, sprite: "MainBGPanelBlue", m_Type: 1, color: [1.0, 1.0, 1.0, 1.0]}], children: kids},
        actions: #{"Red": "send_red", "Green": "send_green", "Pink": "send_pink"}}}
}
fn panels() {
    let out = [];
    for p in this.players { out.push(this.panel(p)); }
    out
}

fn on_match_start(ctx) {
    this.players = ctx.event.players;
    this.lane = #{};
    this.lives = #{};
    this.eco = #{};
    let i = 0;
    for p in this.players {
        this.lane[key(p)] = i % track_count();
        this.lives[key(p)] = start_lives();
        this.eco[key(p)] = start_eco();
        i += 1;
    }
    this.ticks = 0;
    this.wave = 0;
    this.over = false;
    this.panels()
}

// Native rounds never start: the waves are this mod's.
fn before_round_start(ctx) { #{cancel: true} }

fn wave_of(k) {
    let list = [["Red", 12], ["Blue", 12], ["Green", 14], ["Yellow", 12], ["Pink", 14], ["Black", 10],
                ["White", 10], ["Zebra", 10], ["Lead", 8], ["Rainbow", 10], ["Ceramic", 8], ["Moab", 1]];
    if k < list.len() { return list[k]; }
    ["Ceramic", 8 + 4 * (k - list.len())]
}
fn on_tick(ctx) {
    if this.over { return []; }
    let out = [];
    this.ticks += 1;
    if this.ticks % eco_every() == 0 {
        for p in this.players { out.push(#{op: "cash", amount: this.eco[key(p)], player: p}); }
        out += this.panels();
    }
    if this.ticks % wave_every() == 0 {
        let w = wave_of(this.wave);
        this.wave += 1;
        for p in this.players { out.push(#{op: "spawn", name: w[0], count: w[1], spacing: 0.4, path: this.track_of(p)}); }
    }
    // Lives at 0 (before_leak can't send commands): those players lose.
    let losers = [];
    for p in this.players { if this.lives[key(p)] <= 0 { losers.push(p); } }
    if losers.len() > 0 {
        this.over = true;
        out.push(#{op: "end_match", losers: losers});
    }
    out
}

fn send(ctx, i) {
    let p = ctx.player;
    let s = sends()[i];
    if this.over || cash_of(p) < s[3] { return []; }
    this.eco[key(p)] += s[4];
    let out = [#{op: "cash", amount: -s[3], player: p}];
    for q in this.players {
        if q != p { out.push(#{op: "spawn", name: s[1], count: s[2], spacing: 0.25, path: this.track_of(q)}); }
    }
    out.push(this.panel(p));
    out
}
fn send_red(ctx) { this.send(ctx, 0) }
fn send_green(ctx) { this.send(ctx, 1) }
fn send_pink(ctx) { this.send(ctx, 2) }

// A leak costs the lane's player.
fn before_leak(ctx) {
    for p in this.players {
        if this.track_of(p) == ctx.event.path { this.lives[key(p)] -= ctx.event.lives.to_int(); }
    }
    #{cancel: true}
}

// Towers shoot at their own lane only.
fn before_fire(ctx) {
    if ctx.event.target != () && ctx.event.path != this.track_of(ctx.event.player) { return #{skip: true}; }
    #{}
}

// Towers go on their player's side: nearer their own lane than any other.
fn before_place(ctx) {
    let at = closest_point(ctx.event.position[0], ctx.event.position[1]);
    #{cancel: at.path != this.track_of(ctx.event.player)}
}

// The one left wins.
fn on_player_left(ctx) {
    this.players = ctx.event.players;
    if this.over { return []; }
    this.over = true;
    [#{op: "end_match", winners: ctx.event.players}]
}
