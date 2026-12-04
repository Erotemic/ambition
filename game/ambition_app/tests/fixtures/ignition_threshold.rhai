fn declare() {
    #{ provider: "ignition_test", key: "threshold",
       schemas: [],
       entries: [#{ key: "fire", phase: "boss_conduct",
           trigger: #{ port: "boss_conduct", selector: "mockingbird" },
           reads: [], writes: [], requests: ["ignition"], limit: 1 }] }
}

fn fire() {
    let boss = this.trigger;
    if !boss.alive || boss.health > 30 {
        this.requests.push(request("ignition", #{key: "anger", intensity: 0.0}));
        return;
    }
    let cold = boss.health <= 10;
    this.requests.push(request("ignition", #{
        key: "anger",
        look: if cold { "ignition_test.violet" } else { "fire" },
        intensity: if cold { 1.7 } else { 1.2 },
    }));
}
