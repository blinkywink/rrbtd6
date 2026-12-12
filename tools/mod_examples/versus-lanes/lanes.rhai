// Versus Lanes: two players, a lane each, in a private co-op room (play it on its map, Twin Lanes,
// or on Infernal: track 0 is the top lane, track 1 the bottom one). The Rust twin is src/lib.rs.
//
// - Native rounds never start (before_round_start cancels them): a wave goes down every lane
//   every 20 seconds, harder each time (wave_of), with a regrow and a camo wave on the way.
// - Each player gets income every 6 seconds; sending bloons to the other lanes costs cash and
//   raises it. Cheap sends pay back best, dear ones hurt most; the bigger ones unlock as the
//   waves go by (sends). The send panel is each player's own (widget `player`): their lane,
//   lives, income, the next wave and its countdown, and the sends.
// - Lives are the mod's: a leak costs that lane's player, not the shared lives (before_leak
//   cancels it). At 0 the match ends (end_match); if everyone falls in the same second the one
//   with the most lives left wins. A player leaving hands the others the win.
// - Towers shoot only at their own lane (before_fire skip) and go only on their own side
//   (before_place; the panel says so when a placement is refused).

// (Hooks see only their arguments and `this`: settings are functions.)
fn start_lives() { 100 }
fn start_income() { 60 }
fn income_every() { 6 }   // on_tick calls (tick_interval 60: one a second)
fn wave_every() { 20 }
fn warn_for() { 4 }       // how long the panel says why a placement was refused (seconds)

// What a player can send: [bloon (the button's node), the panel's name for it, count, cost,
// income gained, waves that must have gone first, the button's event].
fn sends() {
    [["Red", "Red", 8, 25, 1, 0, "send_red"], ["Blue", "Blue", 6, 40, 2, 0, "send_blue"],
     ["Green", "Green", 6, 60, 3, 1, "send_green"], ["Yellow", "Yellow", 6, 100, 5, 2, "send_yellow"],
     ["Pink", "Pink", 6, 150, 7, 3, "send_pink"], ["Lead", "Lead", 4, 220, 8, 5, "send_lead"],
     ["Rainbow", "Rainbow", 5, 450, 12, 7, "send_rainbow"], ["Ceramic", "Ceramic", 4, 900, 15, 9, "send_ceramic"],
     ["Moab", "MOAB", 1, 1500, 0, 11, "send_moab"]]
}
// Wave `k` (from 0): [bloon, the panel's name for it, count, camo, regrow]. Past the list:
// Ceramics and MOABs in turn, more each time.
fn wave_of(k) {
    let list = [["Red", 12], ["Blue", 12], ["Green", 14], ["Yellow", 12], ["Pink", 14], ["Black", 10], ["White", 10], ["Zebra", 10],
                ["Lead", 8], ["Rainbow", 10], ["Ceramic", 8], ["Moab", 1]];
    if k < list.len() { return [list[k][0], if list[k][0] == "Moab" { "MOAB" } else { list[k][0] }, list[k][1], false, false]; }
    if k == 12 { return ["Rainbow", "Rainbow", 16, false, true]; }
    if k == 13 { return ["Pink", "Pink", 10, true, false]; }
    if k == 14 { return ["Ceramic", "Ceramic", 14, false, false]; }
    if k == 15 { return ["Moab", "MOAB", 2, false, false]; }
    let n = k - 16;
    if n % 2 == 0 { return ["Ceramic", "Ceramic", min(16 + 2 * n, 120), false, false]; }
    ["Moab", "MOAB", min(3 + n / 2, 30), false, false]
}

// The panel (900 x 860) is anchored to the screen's left edge (`ax` 0) and centred, between the
// two lanes on Twin Lanes; what is in it is anchored to its centre (0.5).
fn rect(x, y, w, h, ax) {
    #{anchor_min: [ax, 0.5], anchor_max: [ax, 0.5], pos: [x, y], size: [w, h], pivot: [0.5, 0.5], scale: [1.0, 1.0], rot_z: 0.0}
}
fn label(name, text, y, w, size) {
    #{name: name, active: true, rect: rect(0.0, y, w, 80.0, 0.5),
      comps: [#{type: "TextMeshProUGUI", enabled: true, m_text: text, m_fontSize: size, color: [1.0, 1.0, 1.0, 1.0]}], children: []}
}
// A send's button: what it sends and costs, or the wave that unlocks it.
fn button(s, open, x, y, w) {
    let caption = if !open { `${s[1]} after wave ${s[5]}` } else if s[4] > 0 { `${s[2]} ${s[1]} $${s[3]} +$${s[4]}` } else { `${s[2]} ${s[1]} $${s[3]}` };
    let tint = if open { [1.0, 1.0, 1.0, 1.0] } else { [0.55, 0.55, 0.55, 0.9] };
    let b = #{name: s[0], active: true, rect: rect(x, y, w, 100.0, 0.5),
      comps: [#{type: "Image", enabled: true, sprite: "GreenBtnLong", m_Type: 1, color: tint}, #{type: "Button", enabled: open}],
      children: []};
    b.children.push(label("Caption", caption, 0.0, w - 20.0, 40.0));
    b
}
fn lane_name(lane) { if lane == 0 { "Top lane" } else if lane == 1 { "Bottom lane" } else { `Lane ${lane + 1}` } }

fn key(p) { `${p}` }
// The lane (track) of player `p`: the players in slot order take tracks 0, 1, ...
fn track_of(p) { if this.lane.contains(key(p)) { this.lane[key(p)] } else { -1 } }
fn shown(lives) { if lives < 0 { 0 } else { lives } }
fn panel(p) {
    let top = `${lane_name(this.track_of(p))}   Lives ${shown(this.lives[key(p)])}   Foe`;
    for q in this.players { if q != p { top += ` ${shown(this.lives[key(q)])}`; } }
    let next = wave_of(this.wave);
    let kind = (if next[3] { "Camo " } else { "" }) + (if next[4] { "Regrow " } else { "" }) + next[1];
    let kids = [label("Lives", top, 370.0, 860.0, 46.0),
        label("Income", `Income $${this.income[key(p)]} every ${income_every()} s`, 300.0, 860.0, 42.0),
        label("Wave", `Wave ${this.wave + 1} in ${wave_every() - this.ticks % wave_every()} s: ${next[2]} ${kind}`, 230.0, 860.0, 42.0)];
    let actions = #{};
    let i = 0;
    for s in sends() {
        let open = this.wave >= s[5];
        if i < 8 { kids.push(button(s, open, if i % 2 == 0 { -215.0 } else { 215.0 }, 130.0 - 110.0 * (i / 2).to_float(), 410.0)); }
        else { kids.push(button(s, open, 0.0, -310.0, 840.0)); }
        actions[s[0]] = s[6];
        i += 1;
    }
    let note = if this.warn[key(p)] > 0 { "Build on your own side of the map" } else { "Sending bloons raises your income" };
    kids.push(label("Note", note, -390.0, 860.0, 36.0));
    #{op: "ui", widget: #{id: `send${p}`, player: p,
        tree: #{name: "Send", active: true, rect: rect(480.0, 0.0, 900.0, 860.0, 0.0),
            comps: [#{type: "Image", enabled: true, sprite: "MainBGPanelBlue", m_Type: 1, color: [1.0, 1.0, 1.0, 1.0]}], children: kids},
        actions: actions}}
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
    this.income = #{};
    this.warn = #{};
    let i = 0;
    for p in this.players {
        this.lane[key(p)] = i % track_count();
        this.lives[key(p)] = start_lives();
        this.income[key(p)] = start_income();
        this.warn[key(p)] = 0;
        i += 1;
    }
    this.ticks = 0;
    this.wave = 0;
    this.over = false;
    let out = this.panels();
    // How to play, to each player (their own OK popup).
    for p in this.players {
        out.push(#{op: "popup", player: p, title: "Versus Lanes", body:
            `You defend the ${lane_name(this.track_of(p))}. Build on your side of the map: your monkeys only pop bloons in your own lane.` + "\n\n"
            + `A wave comes down every lane every ${wave_every()} seconds, and you get income every ${income_every()} seconds. The panel on the left `
            + "sends bloons to the other lane, which costs cash and raises your income. Bigger bloons unlock as the waves go by.\n\n"
            + `You have ${start_lives()} lives. The first player to run out loses.`});
    }
    out
}

// Native rounds never start: the waves are this mod's.
fn before_round_start(ctx) { #{cancel: true} }

fn launch(w, spacing, path) { #{op: "spawn", name: w[0], count: w[2], spacing: spacing, path: path, camo: w[3], regrow: w[4]} }
fn on_tick(ctx) {
    if this.over { return []; }
    let out = [];
    this.ticks += 1;
    if this.ticks % income_every() == 0 {
        for p in this.players { out.push(#{op: "cash", amount: this.income[key(p)], player: p}); }
    }
    if this.ticks % wave_every() == 0 {
        let w = wave_of(this.wave);
        this.wave += 1;
        for p in this.players { out.push(launch(w, 0.4, this.track_of(p))); }
    }
    for p in this.players { if this.warn[key(p)] > 0 { this.warn[key(p)] -= 1; } }
    // (The countdown, the lives and the unlocked sends: the panels follow every second.)
    out += this.panels();
    // Lives at 0 (before_leak can't send commands): those players lose. Everyone at once: the
    // most lives left wins (a tie: no one does).
    let losers = [];
    let best = ();
    for p in this.players {
        let l = this.lives[key(p)];
        if l <= 0 { losers.push(p); }
        if best == () || l > best { best = l; }
    }
    if losers.len() > 0 {
        if losers.len() == this.players.len() {
            let below = [];
            for p in this.players { if this.lives[key(p)] < best { below.push(p); } }
            if below.len() > 0 { losers = below; }
        }
        this.over = true;
        out.push(#{op: "end_match", losers: losers});
    }
    out
}

fn send(ctx, i) {
    let p = ctx.player;
    let s = sends()[i];
    if this.over || this.wave < s[5] || cash_of(p) < s[3] { return []; }
    this.income[key(p)] += s[4];
    let out = [#{op: "cash", amount: -s[3], player: p}];
    for q in this.players {
        if q != p { out.push(launch([s[0], s[1], s[2], false, false], 0.25, this.track_of(q))); }
    }
    out.push(this.panel(p));
    out
}
fn send_red(ctx) { this.send(ctx, 0) }
fn send_blue(ctx) { this.send(ctx, 1) }
fn send_green(ctx) { this.send(ctx, 2) }
fn send_yellow(ctx) { this.send(ctx, 3) }
fn send_pink(ctx) { this.send(ctx, 4) }
fn send_lead(ctx) { this.send(ctx, 5) }
fn send_rainbow(ctx) { this.send(ctx, 6) }
fn send_ceramic(ctx) { this.send(ctx, 7) }
fn send_moab(ctx) { this.send(ctx, 8) }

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
    if at.path == this.track_of(ctx.event.player) { return #{}; }
    if this.warn.contains(key(ctx.event.player)) { this.warn[key(ctx.event.player)] = warn_for(); }
    #{cancel: true}
}

// The one left wins.
fn on_player_left(ctx) {
    this.players = ctx.event.players;
    if this.over { return []; }
    this.over = true;
    [#{op: "end_match", winners: ctx.event.players}]
}
