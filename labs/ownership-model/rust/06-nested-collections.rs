// Hand-written as the Rust emitter would print 06-nested-collections.canoa (draft 1, TGT3).
#![forbid(unsafe_code)]
#[macro_use]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;

#[derive(Clone, Debug, PartialEq)]
struct Member {
    name: String,
    roles: Set<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Team {
    name: String,
    members: Vec<Member>,
    scores: Map<String, i64>,
}

#[derive(Clone, Debug, PartialEq)]
struct Org {
    teams: Map<String, Team>,
    tags: Set<String>,
}

// xs: read-only (the body returns a part of it, not the whole) -> &[Member]
fn first(xs: &[Member]) -> Member {
    // return: a part of a read-only parameter; the result is owned by the caller (VAL5) -> COPY
    xs[0].clone()
}

// A copy of a `T` needs the bound `T: Clone` on every generic function (FINDING F6-1).
fn first_of<T: Clone>(xs: &[T]) -> Option<T> {
    // conditional: a temporary; its first branch stores a part of a read-only parameter -> COPY
    if xs.len() > 0 { Some(xs[0].clone()) } else { None }
}

// m: owned (the body stores it with `push`)
fn register(all: &mut Vec<Member>, m: Member) {
    all.push(m); // owned parameter of push: a local at its last use -> MOVE
}

// team: owned (the body stores it with `set`)
fn add_team(org: &mut Org, team: Team) {
    // owned parameter of add: `team.name` is a part of a local that is used below -> COPY
    org.tags.add(team.name.clone());
    // key: `team` is used again in this call -> COPY. value: a local at its last use -> MOVE
    org.teams.set(team.name.clone(), team);
}

fn team_size(org: &Org, name: &str) -> i64 {
    // AMBIGUOUS in draft 1: `map.get(k)` is a call ("a function result is always owned", VAL5: a
    // copy of the whole team) or an index access ("reading never copies", VAL4). Here: a view -> ALIAS
    let team = org.teams.get(name);
    match team {
        None => 0,
        Some(team) => team.members.len() as i64,
    }
}

fn roles(m: &Member) -> String {
    // a `let` string that is only appended to: a builder (STR4)
    let mut text = String::new();
    for role in m.roles.iter() {
        if !text.is_empty() {
            text.push_str("+");
        }
        text.push_str(role);
    }
    template!(m.name, ":", text)
}

fn describe(team: &Team) -> String {
    let mut parts: Vec<String> = Vec::new();
    for m in &team.members {
        parts.push(roles(m)); // temporary -> MOVE
    }
    for (who, score) in team.scores.iter() {
        parts.push(template!(who, "=", *score)); // temporary -> MOVE
    }
    template!(team.name, " [", parts.join(" "), "]")
}

fn main() {
    let mut org = Org { teams: Map::new(), tags: Set::new() };

    let mut ana = Member { name: "Ana".to_string(), roles: Set::from_items(vec!["admin".to_string()]) };
    let bia = Member { name: "Bia".to_string(), roles: Set::from_items(vec!["dev".to_string()]) };

    let mut core = Team { name: "core".to_string(), members: Vec::new(), scores: Map::new() };
    register(&mut core.members, ana.clone()); // owned parameter: `ana` is used below -> COPY
    register(&mut core.members, bia); // owned parameter: a local at its last use -> MOVE
    ana.roles.add("owner".to_string());
    core.scores.set("ana".to_string(), 10);
    core.scores.set("bia".to_string(), 7);

    add_team(&mut org, core.clone()); // owned parameter: `core` is changed and used below -> COPY
    core.name = "core-2".to_string();
    core.members[0].roles.add("lead".to_string());
    core.scores.set("ana".to_string(), 11);
    add_team(&mut org, core); // owned parameter: a local at its last use -> MOVE

    println!("{}", roles(&ana));
    println!("{}", describe(org.teams.get("core").unwrap())); // `x!`: a trap on null
    println!("{}", describe(org.teams.get("core-2").unwrap()));

    // binding `f`: the call result is a temporary -> MOVE (the copy is inside `first`)
    let f = first(&org.teams.get("core").unwrap().members);
    let mut g = first_of(&org.teams.get("core-2").unwrap().members);
    if g.is_some() {
        g.as_mut().unwrap().roles.add("guest".to_string());
        println!("{}", roles(g.as_ref().unwrap()));
    }
    println!("{}", roles(&f));
    println!("{}", roles(&org.teams.get("core-2").unwrap().members[0]));
    println!(
        "{}",
        template!(team_size(&org, "core"), " ", team_size(&org, "none"), " ", org.tags.size(), " ", org.tags.has("core-2"))
    );

    // binding to a `const` that is only read -> ALIAS.
    // AMBIGUOUS in draft 1: "while that const lives". `org` is changed after the last use of
    // `team` and before the end of its scope. Liveness: alias (rustc accepts). Scope: a copy.
    let team = org.teams.get("core").unwrap();
    let size = team.members.len() as i64;
    org.teams.set("empty".to_string(), Team { name: "empty".to_string(), members: Vec::new(), scores: Map::new() });
    println!("{}", template!(size, " ", org.teams.size()));
}
