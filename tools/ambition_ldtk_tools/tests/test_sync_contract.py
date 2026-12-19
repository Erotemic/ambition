"""`def sync-contract`: a world gains the fields the entity contract rules on."""

from __future__ import annotations

from ambition_ldtk_tools.edit import sync_contract


def _project():
    return {"defs": {"entities": [{"identifier": "ChestSpawn", "uid": 1, "fieldDefs": [
        {"identifier": "reward", "__type": "String", "uid": 2}]}], "enums": [], "layers": [], "tilesets": [],
        "levelFields": []}, "nextUid": 100, "levels": []}


def test_a_world_gains_the_contract_fields_it_lacks_and_keeps_the_rest():
    contracts = {"ChestSpawn": {"fields": [{"name": "reward"}, {"name": "renews", "sample": "true"},
                                           {"name": "opened", "sample": "true"}]},
                 "Unplaced": {"fields": [{"name": "x", "sample": "1"}]}}
    project = _project()
    lines = sync_contract.sync(project, contracts, {("ChestSpawn", "opened"): ("Bool", False)})
    names = [fd["identifier"] for fd in project["defs"]["entities"][0]["fieldDefs"]]
    assert names == ["reward", "renews", "opened"]
    assert lines == ["ChestSpawn.renews: Bool (from the contract)", "ChestSpawn.opened: Bool (from a sibling world)"]
    assert sync_contract.missing(project, contracts) == []  # idempotent: nothing left to add


def test_the_contract_types_a_field_no_world_has_yet():
    assert sync_contract.contract_type({"values": ["Left", "Right"]})[0] == "String"
    assert sync_contract.contract_type({"sample": "true"})[0] == "Bool"
    assert sync_contract.contract_type({"sample": "1"})[0] == "Int"
    assert sync_contract.contract_type({"sample": "0.5"})[0] == "Float"
    assert sync_contract.contract_type({"sample": "world.flag_set x"})[0] == "String"
