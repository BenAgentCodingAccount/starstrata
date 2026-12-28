# Medical system: agreed design

Settled with the maintainer on 2026-12-15, over five rounds of questions. Each PR in the plan below keeps this file current.

## Source: /tg/station (copy names and rules, never code or art)

tg is AGPL (code) and CC BY-SA (art). We copy names, rules and rough numbers only, and write our own Rust.

## Decisions

### The body

1. **Body parts and organs.** Every body has six parts: head, chest, left arm, right arm, left leg, right leg. It also has organs, each inside a part:
   - **brain** (head): destroyed means death;
   - **eyes** (head): damaged eyes blur, then black out, the player's view;
   - **heart** (chest): pumps blood. If it fails, suffocation climbs fast;
   - **lungs** (chest): breathing. Damaged lungs take in less air;
   - **liver** (chest): clears toxins. Damaged, toxins stop clearing;
   - **stomach** (chest): no role until food exists.

   The kinds are Rust enums (`BodyPart`, `Organ`). Their sizes, the parts they sit in and every number are in `assets/defs/medical.ron`.
2. **Damage types, as in tg.**
   - **Brute and burn:** on body parts.
   - **Toxin, suffocation (oxy) and stamina:** on the whole body.
   - **Organ damage:** on each organ, from 0 up to the organ's maximum.
   - **Clone damage:** left out (tg removed it).
3. **Who has a body.** The player and the crew, with the same component (`Body`) and the same rules.
4. **Wounds: bleeding only, for now.** Heavy brute damage on a part opens a bleed there. Each body has a blood volume that drains while it bleeds, and gauze, sutures or coagulant stop it. Fractures and infection come later.
5. **Blood types: real ABO and Rh, now.**
   - **The types:** A, B, AB and O, each plus or minus. Each person's type is set at spawn from the game's seeded random numbers, at real-world frequencies.
   - **Compatibility:** O− gives to anyone; AB+ takes from anyone.
   - **Wrong-type blood:** while it's in the bloodstream it causes a reaction: toxin damage, plus extra damage to the liver and heart, scaled by how much went in.
   - **Labels:** blood bags and blood drawn by syringe carry their donor's type. The health analyzer and the body scanner show a person's type.

### Getting hurt and going down

6. **Health and stages, as in tg.** Health is 100 minus all damage (brute and burn on every part, plus toxin and suffocation). The stages:
   - **Hurt:** damage slows you, more as it climbs.
   - **Critical (health 0 or less):** you collapse and can't act, and you lose a little more each tick until stabilised.
   - **Dead (health −100 or less, or the brain destroyed):** the body stays in the world, an entity like before; nothing is deleted. Revival comes later.
   - **Stamina:** at 100 it knocks you down for a while, but it doesn't kill.

   Every threshold and rate is in `medical.ron`.
7. **Natural healing is slight.** Blood refills slowly and stamina recovers quickly. Light brute and burn heal very slowly, faster in a bed. Heavy damage and organ damage never heal untreated.
8. **The first damage sources.**
   - **Breathing:** you breathe the tile you stand on. Too little oxygen causes suffocation.
   - **Vacuum:** low pressure does brute damage.
   - **Heat and cold:** burn damage.
   - **Falling through a hole:** brute damage to the legs.
   - **A debug command:** hurts you on demand, for testing.

   Collisions hurting people waits until collisions damage tiles.
9. **Breathing gear.** The existing Oxygen Tank holds a real gas mix that drains as you breathe from it. With a mask on and a tank on your back or in suit storage, you can switch internals on and breathe from the tank instead of the tile.
10. **EVA suits.** A new EVA suit and helmet. Wearing both blocks vacuum damage and most cold. Their weight slows you through encumbrance. The protection values are in the item defs.

### Treatment

11. **Chemistry is a real reagent system.**
    - **How it works:** a body holds reagents in its bloodstream. Each tick they take effect and are used up, and each has an overdose level.
    - **The first reagents (tg names):** bicaridine (brute), kelotane (burn), dylovene (toxin, and clears other reagents), dexalin (suffocation), inaprovaline (stabilises a critical patient), epinephrine (stabilises, helps a stopped heart; toxic in overdose), tricordrazine (a little of everything), saline-glucose (refills blood), coagulant (slows bleeding), and the organ menders alkysine (brain), imidazoline (eyes) and peridaxon (other organs).
    - **Later:** mixing reagents into new ones, and the chem dispenser.
12. **How reagents get in.**
    - **Pills:** swallowed, slow.
    - **Syringes:** 15 units at a time; they also draw from a bottle or from someone's blood.
    - **Bottles.**
    - **Autoinjectors (medipens):** one-shot and instant.
    - **IV drips:** from a stand into a patient lying beside it.

    Patches are left out.
13. **Wound care.**
    - **Bruise pack:** heals brute on one part.
    - **Suture:** heals more brute and closes a bleed.
    - **Ointment:** heals burn on one part.
    - **Burn mesh:** heals more burn.
    - **Gauze:** stops a bleed.

    Each is a stack with several uses.
14. **Medkits, as in tg.** Their contents are in the defs:
    - **first aid:** 2 bruise packs, 2 ointment, gauze, an epinephrine medipen, a health analyzer;
    - **brute:** 3 bruise packs, 2 gauze, bicaridine pills;
    - **burn:** 3 ointment, burn mesh, kelotane pills;
    - **toxin:** dylovene pills, 2 dylovene syringes;
    - **oxygen:** dexalin pills, 2 inaprovaline medipens;
    - **advanced:** 2 sutures, 2 burn mesh, tricordrazine pills, a coagulant syringe, a health analyzer;
    - **emergency pouch:** gauze, an epinephrine medipen, an inaprovaline medipen;
    - **surgical:** the surgery tools.
15. **Aiming treatment.** As in tg, you pick a body part on the HUD doll (the target zone), and items and later attacks go to it. If the picked part doesn't need the item, it goes to the worst part it helps.
16. **Treating takes time.** It's a timed action, longer on yourself than on someone else, and moving or being moved interrupts it. Pills are almost instant. Every time is in the defs.
17. **Surgery, as in tg, kept short.**
    - **Steps:** a patient lies down, and each operation is three to five tool steps from the defs. Scalpel to cut, hemostat to clamp, retractor to open, circular saw through skull or ribs for the brain, heart, lungs and liver, then the repair or swap, then cautery to close.
    - **The first operations:** repairing an organ, and removing or putting in an organ (so organs can be transplanted). Setting bones comes with fractures.
    - **Stand-in tools:** they work at a lower chance: a kitchen knife or glass shard for the scalpel, wirecutters for the hemostat, a crowbar for the retractor, a welding tool for the cautery.
    - **Success chance by surface:** operating table 100%, medical bed 80%, table 70%, floor 50%. Each step's roll uses the game's seeded random numbers. A failed step does a little brute damage, and you try that step again.
    - **Since then:** limbs are parts too, made parts go in the same sockets, and the crew operate as ordered: [organs.md](organs.md).
    - **Not yet:** anaesthetic and pain.
18. **Medbay machines.**
    - **Operating table.**
    - **Medical bed:** lying in it speeds healing.
    - **IV stand.**
    - **Sleeper:** stabilises its occupant and can inject a few reagents; it uses power.
    - **Body scanner:** a full readout.

    The chem dispenser waits for mixing.

### People and the world

19. **Moving the injured.** You can pull a person or a thing: right-click and choose Pull, and it follows one tile behind you. Carrying over the shoulder comes later.
20. **Crew react, minimally.**
    - **Critical crew:** collapse and stop their routine.
    - **Bleeding crew:** go to the medbay and wait. Since then they are looked after (`care.md`).
    - **Treating others:** nobody yet. A medic role that treats comes later.
21. **The player's death.** When the possessed person dies the view goes to the free camera, to possess someone else. Once nobody is left alive: a death screen with "Load save" and "New game". (Was the death screen at once, from before possession.) Ghosts and revival come later.

### Seeing it

22. **The health doll.**
    - **Where:** the bottom-right of the HUD.
    - **The parts:** coloured green, yellow, orange, then red by damage; grey when lost.
    - **Status icons beside it:** bleeding, critical, low oxygen, too hot or too cold, overdose.
    - **Picking a target:** clicking a part sets the target zone, and the picked part is outlined.
    - **In the terminal:** one text line instead.
    - **The Health page** (crew panel, `view/condition.rs`): each part in words and, for the possessed about themselves, how they feel. What is wrong inside (an organ, poison, too much medicine) shows only as a feeling, never by name. An analyzer they carry (Use analyzer) adds every number until the panel closes. The command view always has them.
23. **Examine text, in words, never numbers.**
    - **Brute:** "a few bruises", then "badly bruised", then "mangled".
    - **Burn:** "minor burns", then "badly burned", then "charred".
    - **Other states:** "is bleeding", "looks pale" (low blood), "is unconscious", "is not breathing".

    Only the health analyzer and the body scanner show numbers.

### Architecture

24. **Where things live.**
    - **Numbers:** `assets/defs/medical.ron` holds the body (parts, organs, thresholds, rates), with reagents and operations in their own files as they arrive.
    - **The kinds and rules:** `src/game/medical/`, kept as small files with one concern each. Its tick system, `medical_system`, sits in `default_schedule()`.
    - **The body's state:** the `Body` component, saved like the others. Each phase that changes the save format bumps `SAVE_VERSION`.
    - **Viewports:** they read the body through `src/game/view/` and choose words and colours themselves.
25. **The demo's medbay.**
    - **Storage:** two of each medkit, a bottle of every reagent, empty syringes, and blood bags of every type plus extra O−.
    - **Furniture:** the operating table, two medical beds, an IV stand, a sleeper and the body scanner, replacing its bunks.
    - **Elsewhere:** each other room's storage holds a first-aid kit.
    - **People:** everyone starts unhurt.

## Plan (one PR each, each playable)

1. **The body.** Done:
   - The body, organs and damage types, the stages from slowed to dead, and natural healing (`src/game/medical/`, `assets/defs/medical.ron`). Health and damage are in hundredths of a point, so slow rates stay whole numbers per tick.
   - Breathing (the tile, or internals from a tank) and EVA suits. The air is oxygen, nitrogen and carbon dioxide; a breath is good with enough oxygen pressure (`breathing.min_oxygen_pa`). Every living body of the player's breathes out on its tile (others' never foul the air: nobody keeps it good for them while they wait to be found) (`exhale_every`, `exhale_amount`): oxygen becomes carbon dioxide, or, on internals, the tank's oxygen goes and only the carbon dioxide reaches the tile. Too much carbon dioxide (`hypercapnia` tiers) stops recovery and adds suffocation. A tank holds oxygen and drains as it is breathed. Internals: `T`.
   - Life support (`life_support` in `tiles.ron`): powered scrubbers take carbon dioxide out and oxygen generators top the oxygen up, on the tiles their fans reach. Without power, the air goes bad.
   - Crew keep out of air that would hurt them as they are dressed (`medical/hazard.rs`, `systems/crew/flee.rs`): with a breath mask and a tank they breathe from it where the air is bad and stay, and turn it off again in good air; without, they drop their job and walk to the nearest good air, stop at the edge of bad air, and don't take jobs in it. The possessed are never moved, and orders come first.
   - The damage sources: vacuum, heat and cold, falls, and the debug keys (`F8`: 10 brute on a random part; `F9`: heal whole).
   - The health doll in the HUD (display only), with status words; one line in the terminal.
   - Not yet: eyes blurring the view (the doll shows BLURRED and BLIND), and a body's own temperature (the tile's counts).
   - Two EVA sets (suit, helmet, oxygen tank, gas mask) start in the storage room's units.
2. **Blood.** Done:
   - Blood volume, in hundredths of a unit (tg's units: a body holds 560). It refills slowly while nothing bleeds. Below the pale line the doll shows LOW BLOOD; lower still the body suffocates (two tiers), and below the death line it dies.
   - Bleeding: brute landing past `bleed.from` on a part opens a bleed there, a share of that brute per tick, capped per part. Small bleeds clot on their own; fast ones need treating (phase 3). Burns don't bleed. The doll shows BLEEDING.
   - Blood types, drawn for each body from the game's random numbers at the frequencies in `medical.ron`, in `PersistId` order. `BloodType::can_give_to` is the ABO and Rh rule; `Body::transfuse` takes blood in, and wrong-type blood starts the reaction (toxin, liver and heart damage, scaled by how much is left, clearing over time). Nothing puts blood in yet: blood bags and syringes come in phases 3 and 5.
   - The death screen: when nobody is left alive the window pauses on "Everyone is dead" with Load save (the escape menu's load list), New game and Quit. The terminal, which has no free camera, says "You died" on the health line when the player dies; Enter starts a new game, Esc quits.
3. **Treatment**, in three PRs:
   - **3a, reagents. Done:**
     - The twelve reagents. What each does is in `assets/defs/reagents.ron`, in hundredths of a unit per tick: healing (brute and burn on the worst part), organ mending, blood, clotting, purging, stabilising and heart support. Each also has an overdose limit and the harm past it. The doll shows OVERDOSE.
     - The ways in: pills (swallowed into the stomach, soaking into the blood at `absorb_per_tick`), bottles, syringes (15 units; they draw from and fill bottles and inject their whole load) and medipens (inject at once, then used up). They are items with `medicine` in `items.ron`. A bottle or syringe keeps what it holds in `MedicineContents`.
     - In the item menu: Swallow, Inject yourself, Draw from …, Fill …, with a bottle carried or in a container in reach. A bottle or syringe's label says what it holds.
     - The storage room's units hold a first stock: pills, two syringes, bottles and both medipens.
     - Only on yourself until 3c.
   - **3b, wound care. Done:**
     - Bruise packs, sutures, ointment, burn mesh and gauze (`wound_care` in `items.ron`), each a stack with one use taken each time. Each goes on the part aimed at if it needs it, else the part that needs it most.
     - Medkits: containers whose `starts_with` in `items.ron` fills them when made, syringes filled too. First aid, brute, burn, toxin, oxygen, advanced and the emergency pouch. The surgical kit comes with surgery, and the health analyzers in the first-aid and advanced kits come in 3c. The storage room holds a first-aid kit and an advanced kit.
     - Treating takes time: each item's `ticks`, longer on yourself (`self_treat_permille`). It shows on the HUD's progress bar ("Using Gauze"). Moving, the patient moving, or going down breaks it off. `Treating` is saved.
     - The target zone: click a part of the health doll to aim at it; it is outlined. The item menu's Apply, Swallow and Inject yourself use it. The terminal has no doll, so it aims at the chest (wound care then goes to the worst part).
   - **3c, others. Done:**
     - Treating someone else: hold the item in the active hand and right-click a crew member within reach (all round): "Treat Engineer with Gauze". `Treat` names the patient; it takes the item's `ticks` (yourself takes longer), and either of you moving breaks it off.
     - The health analyzer (`scans` in `items.ron`; one in the first-aid and advanced kits): "Scan yourself" from its item menu, or held, "Scan Engineer" on someone within reach. The readout shows health, each damage kind, hurt parts and bleeds, hurt organs, blood and its type, the reagents in the blood and any overdose. In the terminal, "Scan yourself" prints it under the inventory.
     - Examine text: inspecting a crew member says what can be seen, in words ("is badly bruised", "has minor burns", "is bleeding", "looks pale", "is unconscious", "is not breathing", "is dead").
     - Not yet: the terminal can't treat or scan others (it has no right-click menu).
4. **People.** Pulling, and crew reactions to injury. **Done:**
   - Pulling (`src/game/pull/`): right-click a person or a loose item beside you and choose "Pull"; it follows into each tile you step off. "Stop pulling" lets go. The hold breaks when it is no longer beside the tile you left (it walked off, or you changed level or grid), when it is picked up, and when you go down. "Pulling <name>" shows under the level badge. Pulling doesn't slow you yet, and the terminal can't pull.
   - Critical crew already collapsed and stopped their routine (phase 1). Bleeding crew now walk to their `medbay` spot (`routines.ron`, one per crew member, by the medbay's bunks) and wait there without wandering; once the bleeding stops they go back to their routine.
5. **The medbay.** The machines, IV drips and blood bags, the body scanner, then surgery. The demo medbay is stocked. **Done:**
   - **Settled before building (2026-12-15):** the machines are tile kinds, built like other furniture; lying down is a state of its own (Lie down / Get up); an IV is hooked up by hand from a hung bag; the sleeper and surgery work through click menus. Split into 5a lying and the machines, 5b blood bags and IV drips, 5c the sleeper, 5d surgery, 5e stocking the demo medbay.
   - **5a, lying down and the machines. Done:**
     - Lying down (`medical/lying.rs`): R lies you down or gets you up (`Rest`); someone down lies too. Lying, you crawl (`lying_step_ticks` extra per step), and can't use tiles, build, pull or treat others, but can handle what you carry and treat yourself. Lying down lets go of a pull. `Lying` is saved. People lying are drawn on their back, their head on the pillow end of a bed whichever way it is turned, and to the right on the floor, and the HUD says "Lying down". The terminal has the R key but no badge.
     - The machines are tile kinds and structures: operating table, medical bed, IV stand, sleeper, body scanner (placeholder sprites until real art; prompts in `docs/art/gemini-art-prompt.md`).
     - Beds heal only someone lying in them: a bunk at `bed_per_tick`, a medical bed faster (`medical_bed_per_tick`). Crew lie down only to be looked after (`care.md`), so they no longer heal faster standing on their bunks.
     - The body scanner (tile use `Scan`, draws power): click it, or "Read the scanner" in its menu, for the full readout of whoever lies on it.
   - **5b, blood bags and IV drips. Done:**
     - Blood bags, one of each type (`blood_bag` in `items.ron`: the donor's type and 200 units). What is left is kept per bag (`BloodLeft`).
     - IV drips (`medical/iv.rs`): hold a blood bag or a bottle and right-click an IV stand within reach: "Hang ... on the IV stand" puts it on the stand's tile (picking it up takes it down). Right-click someone lying beside the stand: "Hook up the IV". Each tick a bag transfuses `iv.blood_per_tick` of its type (wrong blood starts the reaction), a bottle gives `iv.reagents_per_tick` of its reagents. The line comes out when the bag runs dry or is taken, or the patient gets up or is moved away; "Unhook the IV" takes it out. `IvLine` is saved.
     - Not yet: drawing blood with a syringe, and a readout of the bag's blood in the inventory label.
   - **5c, the sleeper. Done:**
     - While powered, a sleeper keeps whoever lies in it stable: a critical body gets no worse, as with inaprovaline (`medical/sleeper.rs`, through `Exposure.stabilised`).
     - Right-click a powered sleeper with someone in it: an "Inject <reagent>" row for each reagent in `medical.ron`'s `sleeper` (inaprovaline, dexalin, bicaridine, kelotane, dylovene). Each gives a `dose`, never past `most` of one reagent in the occupant's blood. The command is `SleeperInject`.
     - The medical machines (sleeper, body scanner) are now power consumers (`TileKind::is_machine`); in 5a they never got power.
   - **5d, surgery. Done:**
     - Tools (`items.ron` 70–74): scalpel, hemostat, retractor, circular saw, cautery, all in the surgical kit (75). Stand-ins: a crowbar for the retractor and a welding tool for the cautery, at 60% (`surgery.ron`'s `tools`). Kitchen knives, glass shards and wirecutters don't exist yet.
     - Operations (`medical/surgery/`) on someone lying down: repair an organ, take one out, or put one in where one is missing. The steps are incise, clamp, retract, saw (only for the brain, heart, lungs and liver), then mend, take out or put in, then close. A cautery closes early at any step.
     - Each step is one use of the held tool. Right-click the patient for its "Operate: ..." rows: with a scalpel, the operations that make sense; mid-operation, the next step if the held tool does it.
     - Chance: the surface's (operating table 100%, medical bed 80%, table 70%, anywhere else 50%) times the tool's, rolled on the seeded random numbers. A failed step does `fail_brute` to the organ's part and is tried again.
     - An organ taken out lies beside the patient as an item (76–81) that keeps its damage (`OrganDamage`). The body marks it missing: failed, and it doesn't heal. Taking out the brain kills. The operation under way is saved on the patient (`Operation`).
     - Not yet: timed steps, bleeding while open, anaesthetic and pain, organ decay outside a body, and the HUD target zone choosing the organ.
   - **5e, the demo medbay. Done:**
     - Its bunks gave way to two medical beds with an IV stand between them; a sleeper and the body scanner stand on the north wall's cable run (both powered), and an operating table by the tables (plan glyphs `B`, `i`, `Z`, `Q`, `X`).
     - Its three storage units hold two of each medkit, a bottle of every reagent, three empty syringes, a blood bag of every type plus two extra O−, and the surgical kit (`demo_scene/storage.rs`).
     - The galley's storage and the first unit of every other level with storage (the reactor hall, the shuttle, the outpost) hold a first-aid kit; the storage room already had one.
   - **Phase 5 is done.**
