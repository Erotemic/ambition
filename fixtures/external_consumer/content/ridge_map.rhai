// The map is shared stock. Each room shows its own part of the route.
fn route(key, room) {
    #{ key: key, phase: "actor_think",
       trigger: #{ port: "story_tick", selector: room },
       asks: #{ purchased: "world.value_is panel.ridge_supplies.map 1" },
       requests: ["hud_value"], limit: 1 }
}

fn declare() {
    #{ provider: "outlander", key: "ridge_map", schemas: [],
       entries: [route("ridge", "outlander_ridge"), route("hollow", "outlander_hollow")] }
}

fn show_route(text) {
    if this.asks.purchased == true {
        this.requests.push(request("hud_value", #{ key: "route", value: text }));
    }
}

fn ridge() { this.show_route("West to the hollow"); }
fn hollow() { this.show_route("West to the cave   /   East to the ridge"); }
