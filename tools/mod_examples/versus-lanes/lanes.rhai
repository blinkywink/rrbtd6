// Versus Lanes: two players, a lane each, in a private co-op room (play it on its map, Twin Lanes,
// or on Infernal: track 0 is the top lane, track 1 the bottom one). The Rust twin is src/lib.rs.
//
// - Native rounds never start (before_round_start cancels them): a wave goes down every lane
//   every 20 seconds, harder each time (wave_of), with a regrow and a camo wave on the way.
// - Each player gets income every 6 seconds; sending bloons to the other lanes costs cash and
//   raises it. Cheap sends pay back best, dear ones hurt most; the bigger ones (camo, regrow
//   and fortified ones among them) unlock as the waves go by (sends). The send panel is each
//   player's own (widget `player`): their lane, lives, income, what they sent and leaked, the
//   next wave and its countdown, the sends, and a line for what just happened (bloons coming
//   their way, a bonus, a refused placement).
// - A wave with no leak pays a bonus when the next one starts. Lives can be bought back, ten at
//   a time, dearer each time.
// - Lives are the mod's: a leak costs that lane's player, not the shared lives (before_leak
//   cancels it). At 0 the match ends (end_match); if everyone falls in the same second the one
//   with the most lives left wins. A player leaving hands the others the win. The panel stays
//   up with the result.
// - Towers shoot only at their own lane (before_fire skip) and go only on their own side
//   (before_place; the panel says so when a placement is refused).

// (Hooks see only their arguments and `this`: settings are functions.)
fn start_lives() { 100 }
fn start_income() { 60 }
fn income_every() { 6 }   // on_tick calls (tick_interval 60: one a second)
fn wave_every() { 20 }
fn warn_for() { 4 }       // how long the panel's last line keeps what just happened (seconds)
// Buying lives: how many, the first price, and how much dearer each purchase is.
fn lives_pack() { 10 }
fn lives_cost() { 400 }
fn lives_cost_step() { 200 }
// A wave with no leak pays this when the next one starts (`wave`: how many have gone).
fn clean_bonus(wave) { min(20 + 10 * wave, 300) }

// What a player can send: [bloon, the panel's name for it, count, cost, income gained, waves
// that must have gone first, the button's event, the button's node, camo, regrow, fortified].
fn sends() {
    [["Red", "Red", 8, 25, 1, 0, "send_red", "Red", false, false, false], ["Blue", "Blue", 6, 40, 2, 0, "send_blue", "Blue", false, false, false],
     ["Green", "Green", 6, 60, 3, 1, "send_green", "Green", false, false, false], ["Yellow", "Yellow", 6, 100, 5, 2, "send_yellow", "Yellow", false, false, false],
     ["Pink", "Pink", 6, 150, 7, 3, "send_pink", "Pink", false, false, false],
     ["Green", "Camo Green", 6, 130, 4, 4, "send_camo_green", "CamoGreen", true, false, false],
     ["Lead", "Lead", 4, 220, 8, 5, "send_lead", "Lead", false, false, false],
     ["Yellow", "Regrow Yellow", 8, 240, 7, 6, "send_regrow_yellow", "RegrowYellow", false, true, false],
     ["Rainbow", "Rainbow", 5, 450, 12, 7, "send_rainbow", "Rainbow", false, false, false],
     ["Ceramic", "Ceramic", 4, 900, 15, 9, "send_ceramic", "Ceramic", false, false, false],
     ["Moab", "MOAB", 1, 1500, 0, 11, "send_moab", "Moab", false, false, false],
     ["Moab", "Fort. MOAB", 1, 2800, 0, 14, "send_fort_moab", "FortMoab", false, false, true]]
}
// Wave `k` (from 0): [bloon, the panel's name for it, count, camo, regrow, fortified]. Past the
// list: Ceramics and MOABs in turn, more each time, fortified from the fifth pair on.
fn wave_of(k) {
    let list = [["Red", 12], ["Blue", 12], ["Green", 14], ["Yellow", 12], ["Pink", 14], ["Black", 10], ["White", 10], ["Zebra", 10],
                ["Lead", 8], ["Rainbow", 10], ["Ceramic", 8], ["Moab", 1]];
    if k < list.len() { return [list[k][0], if list[k][0] == "Moab" { "MOAB" } else { list[k][0] }, list[k][1], false, false, false]; }
    if k == 12 { return ["Rainbow", "Rainbow", 16, false, true, false]; }
    if k == 13 { return ["Pink", "Pink", 10, true, false, false]; }
    if k == 14 { return ["Ceramic", "Ceramic", 14, false, false, false]; }
    if k == 15 { return ["Moab", "MOAB", 2, false, false, false]; }
    let n = k - 16;
    if n % 2 == 0 { return ["Ceramic", "Ceramic", min(16 + 2 * n, 120), false, false, n >= 8]; }
    ["Moab", "MOAB", min(3 + n / 2, 30), false, false, n >= 8]
}

// The panel (1360 x 860) is anchored to the screen's left edge (`ax` 0) and centred, between the
// two lanes on Twin Lanes; what is in it is anchored to its centre (0.5).
fn rect(x, y, w, h, ax) {
    #{anchor_min: [ax, 0.5], anchor_max: [ax, 0.5], pos: [x, y], size: [w, h], pivot: [0.5, 0.5], scale: [1.0, 1.0], rot_z: 0.0}
}
fn label(name, text, y, w, size) {
    #{name: name, active: true, rect: rect(0.0, y, w, 80.0, 0.5),
      comps: [#{type: "TextMeshProUGUI", enabled: true, m_text: text, m_fontSize: size,
                m_enableAutoSizing: true, m_fontSizeMin: 22.0, m_fontSizeMax: size, color: [1.0, 1.0, 1.0, 1.0]}], children: []}
}
// A button: its node, caption, and whether it can be pressed (dimmed when not).
fn button(node, caption, open, x, y, w) {
    let tint = if open { [1.0, 1.0, 1.0, 1.0] } else { [0.55, 0.55, 0.55, 0.9] };
    let b = #{name: node, active: true, rect: rect(x, y, w, 100.0, 0.5),
      comps: [#{type: "Image", enabled: true, sprite: "GreenBtnLong", m_Type: 1, color: tint}, #{type: "Button", enabled: open}],
      children: []};
    b.children.push(label("Caption", caption, 0.0, w - 20.0, 36.0));
    b
}
fn send_text(name, text, x, y, w, size) {
    let t = label(name, text, y, w, size);
    t.rect.pos[0] = x;
    t.rect.size[1] = size + 14.0;
    t
}
fn first_send(wave) {
    let n = 0;
    for s in sends() { if s[5] <= wave { n += 1; } }
    min(6, max(0, n - 4))
}
fn send_grid() {
    let icons = ["Bloons/Red", "Bloons/Blue", "Bloons/Green", "Bloons/Yellow", "Bloons/Pink",
        "Bloons/GreenCamo", "Bloons/Lead", "Bloons/YellowRegrow", "Bloons/Rainbow",
        "Bloons/Ceramic", "UiBloonIcons/MoabIcon", "UiBloonIcons/MoabFortifiedIcon"];
    let actions = #{};
    let kids = [];
    let first = first_send(this.wave);
    let i = first;
    let choices = sends();
    for j in 0..6 {
        let s = choices[i];
        let open = !this.over && this.wave >= s[5];
        let x = if j % 2 == 0 { -83.0 } else { 83.0 };
        let y = 184.0 - 172.0 * (j / 2).to_float();
        let tile = button(s[7], "", open, x, y, 156.0);
        tile.rect.size[1] = 162.0;
        tile.comps[0].sprite = if open { "GreenBtnSquare" } else { "BlueBtnSquare" };
        let price = if open || this.over { send_text("Cost", `$${s[3]}`, 0.0, -39.0, 118.0, 40.0) } else { send_text("Unlock", `W${s[5]}`, 0.0, -39.0, 118.0, 40.0) };
        tile.children = [
            #{name:"Bloon", active:true, rect:rect(-12.0, 21.0, 132.0, 132.0, 0.5),
              comps:[#{type:"Image", enabled:true, sprite:icons[i], m_PreserveAspect:true, color:[1.0,1.0,1.0,1.0]}], children:[]},
            send_text("Count", `x${s[2]}`, 33.0, 30.0, 72.0, 41.0), price];
        kids.push(tile);
        actions[s[7]] = s[6];
        i += 1;
    }
    #{op:"ui", widget:#{id:"sends", bloon_tray:true, tree:tray(kids), actions:actions}}
}
fn tray(kids) {
    let pos = rect(0.0,0.0,358.0,820.0,0.5);
    pos.scale = [1.55,1.55];
    #{name:"Send",active:true,rect:pos,children:kids}
}
fn lane_name(lane) {
    if lane == 0 { if this.split_x { "Left lane" } else { "Top lane" } }
    else if lane == 1 { if this.split_x { "Right lane" } else { "Bottom lane" } }
    else { `Lane ${lane + 1}` }
}

fn key(p) { `${p}` }
// The lane (track) of player `p`: the players in slot order take tracks 0, 1, ...
fn track_of(p) { if this.lane.contains(key(p)) { this.lane[key(p)] } else { -1 } }
fn shown(lives) { if lives < 0 { 0 } else { lives } }
fn price_of_lives(p) { lives_cost() + lives_cost_step() * this.bought[key(p)] }
fn panel(p) {
    let note = if this.warn[key(p)] > 0 { this.note[key(p)] }
        else if this.over { `Sent ${this.sent[key(p)]}   Leaked ${this.leaked[key(p)]}` }
        else { "" };
    let income = if this.over { if this.winners.contains(p) { "You win!" } else if this.winners.len() == 0 { "A draw" } else { "You lose" } } else { `+$${this.income[key(p)]} / ${income_every()}s` };
    let buttons = [label("Title","Send bloons",355.0,330.0,46.0),
        button("BuyLives", `+${lives_pack()} lives $${this.price_of_lives(p)}`, !this.over, 0.0, -327.0, 322.0)];
    let kids = [#{name:"Earnings",active:true,rect:rect(0.0,0.0,362.0,83.0,0.5),
        comps:[#{type:"Image",enabled:true,sprite:"SmallSquareWhiteRound",m_Type:1,color:[0.035,0.09,0.19,0.88]}],
        children:[label("Income",income,0.0,330.0,48.0)]}];
    if note != "" {
        kids.push(#{name:"Notice",active:true,rect:rect(0.0,-96.0,540.0,78.0,0.5),
            comps:[#{type:"Image",enabled:true,sprite:"SmallSquareWhiteRound",m_Type:1,color:[0.035,0.09,0.19,0.94]}],
            children:[label("Note",note,0.0,510.0,38.0)]});
    }
    let pos=rect(336.0,-209.0,0.0,0.0,0.0);
    pos.anchor_min[1]=1.0;
    pos.anchor_max[1]=1.0;
    [#{op:"ui",widget:#{id:`send${p}`,player:p,bloon_tray:true,tree:tray(buttons),actions:#{BuyLives:"buy_lives"}}},
     #{op:"ui",widget:#{id:`info${p}`,player:p,tree:#{name:"Status",active:true,rect:pos,children:kids}}}]
}
// What the panel's last line says for a few seconds.
fn tell(p, text) {
    if this.warn.contains(key(p)) { this.note[key(p)] = text; this.warn[key(p)] = warn_for(); }
}
fn scoreboard() {
    let next = wave_of(this.wave);
    let kind = (if next[3] { "Camo " } else { "" }) + (if next[4] { "Regrow " } else { "" }) + (if next[5] { "Fortified " } else { "" }) + next[1];
    let wave = if this.over { "Match over" }
        else { `Wave ${this.wave + 1} in ${wave_every() - this.ticks % wave_every()} s: ${next[2]} ${kind}` };

    let kids = [];
    let n = this.players.len();
    let i = 0;
    for p in this.players {
        let x = (i.to_float() - (n-1).to_float()*0.5) * (if n > 2 { 420.0 } else { 920.0 });
        let color = if i%2==0 { [0.03,0.30,0.65,0.94] } else { [0.75,0.16,0.08,0.94] };
        kids.push(#{name:`Player${p}`,active:true,rect:rect(x,0.0,350.0,136.0,0.5),
            comps:[#{type:"Image",enabled:true,sprite:"SmallSquareWhiteRound",m_Type:1,color:color}],
            children:[label("Lane",`P${p+1}  ${this.lane_name(this.track_of(p))}`,31.0,326.0,38.0),
                label("Lives",`Lives ${shown(this.lives[key(p)])}`,-22.0,326.0,57.0)]});
        i += 1;
    }
    let y = if n > 2 { -151.0 } else { 0.0 };
    kids.push(#{name:"Next",active:true,rect:rect(0.0,y,540.0,114.0,0.5),
        comps:[#{type:"Image",enabled:true,sprite:"SmallSquareWhiteRound",m_Type:1,color:[0.035,0.09,0.19,0.91]}],
        children:[label("Wave",wave,0.0,506.0,44.0)]});
    let pos = rect(-315.0,-105.0,0.0,0.0,0.5);
    pos.anchor_min[1]=1.0;
    pos.anchor_max[1]=1.0;
    #{op:"ui",widget:#{id:"score",hide_lives:true,hide_round:true,tree:#{name:"Score",active:true,rect:pos,children:kids}}}
}
fn panels() {
    let out = [this.scoreboard()];
    for p in this.players { out += this.panel(p); }
    out
}

fn on_match_start(ctx) {
    this.players = ctx.event.players;
    this.split_x = false;
    if track_count() >= 2 {
        let a = point_at(0, 0.0);
        let b = point_at(1, 0.0);
        this.split_x = a.x < 0.0 && b.x > 0.0 && a.y * b.y < 0.0;
    }
    this.lane = #{};
    this.lives = #{};
    this.income = #{};
    this.warn = #{};
    this.note = #{};
    this.sent = #{};
    this.leaked = #{};
    this.bought = #{};
    this.clean = #{};
    this.winners = [];
    let i = 0;
    for p in this.players {
        this.lane[key(p)] = i % track_count();
        this.lives[key(p)] = start_lives();
        this.income[key(p)] = start_income();
        this.warn[key(p)] = 0;
        this.note[key(p)] = "";
        this.sent[key(p)] = 0;
        this.leaked[key(p)] = 0;
        this.bought[key(p)] = 0;
        this.clean[key(p)] = true;
        i += 1;
    }
    this.ticks = 0;
    this.wave = 0;
    this.over = false;
    let out = [this.send_grid()];
    out += this.panels();
    out
}

// Native rounds never start: the waves are this mod's.
fn before_round_start(ctx) { #{cancel: true} }

fn launch(w, spacing, path) { #{op: "spawn", name: w[0], count: w[2], spacing: spacing, path: path, camo: w[3], regrow: w[4], fortified: w[5]} }
fn on_tick(ctx) {
    if this.over { return []; }
    let out = [];
    this.ticks += 1;
    if this.ticks % income_every() == 0 {
        for p in this.players { out.push(#{op: "cash", amount: this.income[key(p)], player: p}); }
    }
    for p in this.players { if this.warn[key(p)] > 0 { this.warn[key(p)] -= 1; } }
    if this.ticks % wave_every() == 0 {
        // The wave before went by without a leak: a bonus.
        if this.wave > 0 {
            for p in this.players {
                if this.clean[key(p)] {
                    let bonus = clean_bonus(this.wave);
                    out.push(#{op: "cash", amount: bonus, player: p});
                    this.tell(p, `No leaks last wave: +$${bonus}`);
                }
            }
        }
        let w = wave_of(this.wave);
        this.wave += 1;
        for p in this.players { this.clean[key(p)] = true; out.push(launch(w, 0.4, this.track_of(p))); }
    }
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
        for p in this.players { if !losers.contains(p) { this.winners.push(p); } }
    }
    let wave = this.wave;
    if this.over || (this.ticks % wave_every() == 0 && sends().some(|s| s[5] == wave)) {
        out.push(this.send_grid());
    }
    // (The countdown, the lives, the unlocked sends, the result: the panels follow every second.)
    out += this.panels();
    if this.over { out.push(#{op: "end_match", winners: this.winners}); }
    out
}

fn send(ctx, i) {
    let p = ctx.player;
    let s = sends()[i];
    if this.over || i < first_send(this.wave) || this.wave < s[5] || cash_of(p) < s[3] { return []; }
    this.income[key(p)] += s[4];
    this.sent[key(p)] += s[2];
    let out = [#{op: "cash", amount: -s[3], player: p}];
    for q in this.players {
        if q != p {
            out.push(launch([s[0], s[1], s[2], s[8], s[9], s[10]], 0.25, this.track_of(q)));
            this.tell(q, `Incoming: ${s[2]} ${s[1]}`);
            out += this.panel(q);
        }
    }
    out += this.panel(p);
    out
}
// Ten lives back, dearer each time.
fn buy_lives(ctx) {
    let p = ctx.player;
    if this.over || !this.lives.contains(key(p)) { return []; }
    let cost = this.price_of_lives(p);
    if this.lives[key(p)] <= 0 || cash_of(p) < cost { return []; }
    this.lives[key(p)] += lives_pack();
    this.bought[key(p)] += 1;
    this.tell(p, `+${lives_pack()} lives`);
    let out = [#{op: "cash", amount: -cost, player: p}];
    out += this.panels();
    out
}
fn send_red(ctx) { this.send(ctx, 0) }
fn send_blue(ctx) { this.send(ctx, 1) }
fn send_green(ctx) { this.send(ctx, 2) }
fn send_yellow(ctx) { this.send(ctx, 3) }
fn send_pink(ctx) { this.send(ctx, 4) }
fn send_camo_green(ctx) { this.send(ctx, 5) }
fn send_lead(ctx) { this.send(ctx, 6) }
fn send_regrow_yellow(ctx) { this.send(ctx, 7) }
fn send_rainbow(ctx) { this.send(ctx, 8) }
fn send_ceramic(ctx) { this.send(ctx, 9) }
fn send_moab(ctx) { this.send(ctx, 10) }
fn send_fort_moab(ctx) { this.send(ctx, 11) }

// A leak costs the lane's player.
fn before_leak(ctx) {
    for p in this.players {
        if this.track_of(p) == ctx.event.path {
            let lost = ctx.event.lives.to_int();
            this.lives[key(p)] -= lost;
            this.leaked[key(p)] += lost;
            if lost > 0 { this.clean[key(p)] = false; }
        }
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
    let side = if this.split_x { if ctx.event.position[0] < 0.0 { 0 } else { 1 } }
        else { closest_point(ctx.event.position[0], ctx.event.position[1]).path };
    if side == this.track_of(ctx.event.player) { return #{}; }
    this.tell(ctx.event.player, "Build on your own side of the map");
    #{cancel: true}
}

// The one left wins.
fn on_player_left(ctx) {
    this.players = ctx.event.players;
    if this.over { return []; }
    this.over = true;
    this.winners = ctx.event.players;
    let out = [this.send_grid()];
    out += this.panels();
    out.push(#{op: "end_match", winners: this.winners});
    out
}
