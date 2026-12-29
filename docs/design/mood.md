# Mood, sleep, rooms, dirt and relationships

**Status: steps 1 and 2 are built.** Step 1 (`src/game/mood/`): mood, its causes,
what it does to work speed, the crew list's bars and the Mood page; breakdowns
(`breakdown.rs`), their alerts and the mark by the head; talking someone down
(`talk.rs`). Left out: binges on medicine (they only eat). Step 2: the ship's
clock and people's schedules (`src/game/clock/`), tiredness, sleep and bunks
(`src/game/sleep/`), and fun (`src/game/fun/`), with their numbers in `day.ron`.
Steps 3 to 5 are planned. Decided with the user on 2026-12-26. Entries
marked *(default)* were filled in when this was written; the user has not been
asked about them.

## Rules for all of it

- **Nothing is hidden.** Every number that changes mood is shown, with its
  cause. So are the odds of anything left to chance, before it is tried.
- **By hand too.** Whatever crew do by themselves here, a possessed person can
  do from the window, and faster (AGENTS.md, "Possession").
- **Forgiving.** Fed, rested crew in plain rooms sit a little above the middle.
  Breakdowns come of real trouble: deaths, hunger, raids in a row.
- Numbers go in `assets/defs/mood.ron` *(default)*. Only the player's people
  have moods, as only they go hungry *(default)*.

## Step 1: mood

- **Mood** goes from 0 to 100. It drifts toward the sum of a person's
  *thoughts*: each has a cause, a plus or minus, and a time it lasts or a
  condition it lasts for *(default)*.
- **Causes:**
  - Body and meals: hunger, pain from injuries, how good the last meal was.
  - Surroundings: darkness, bad air, cold, heat, fire, bodies left lying.
  - Events: a crewmate dying, a raid, beating one, someone rescued and joining.
- **Effects:** good mood works a little faster, bad mood slower. Very low mood
  risks a breakdown, and always warns first.
- **Breakdowns** pass with time:
  - Mostly refusing to work (they shut themselves away or wander, and ignore
    jobs and orders), sometimes a binge on food or medicine.
  - Smashing things and starting fights are rare outliers with a very low
    chance, never with guns. Fights wait for grudges (step 5).
- **Possessed:** mood still moves and still sets their work speed, but they
  never break down while possessed. If still miserable they may once let go.
- **Talking someone down** is for a possessed person only, on purpose: crew
  never do it by themselves. Face them and use them; the odds show first, then
  a 10-second bar. About 50% for strangers, 85% for friends, 15% for enemies
  (all strangers until step 5). Failing means a minute's wait; between enemies
  it can make things worse.
- **UI:** a mood bar on each crew list entry; an icon over the head of anyone
  unhappy; a bar alert for anyone near breaking or broken down. A click lists
  every thought with its number and time left.

## Step 2: day clock, sleep and fun

- **A ship clock**, always shown: a day is 24 minutes at normal speed, so a
  game hour is a minute (600 ticks). It replaces the 30-second shifts.
- **Schedules:** Day, Evening or Night per person in one click, or sleep, work
  and free time painted hour by hour. New crew are spread out so that someone
  is always awake.
- **Tiredness:** about 8 hours' sleep a day. Being worn out, or sleeping on the
  floor, lowers mood. Alarms wake people. So do orders and possessing them,
  which they mind if they are short of sleep.
- **Bunks:** each person claims a free one; click a bunk to give it to another.
- **Fun** is a need with its own bar, filled in free time by sitting together
  in a common room, eating, and things to play with (a card table, an arcade).

## Step 3: rooms and art

- **Rooms** are what walls and doors close off. Each has a type from what is in
  it: one bunk is a bedroom, more a dorm, tables and food a mess.
- **Quality** comes from size, beauty, light and dirt. Exposed subfloor and bad
  lighting count against it. A private bedroom lifts mood more than a dorm.
- **Art** (statues, paintings, plants) has beauty. Simple pieces are built, their
  quality by the builder's skill; finer ones come from traders and wrecks.
- **UI:** an overlay that colours rooms from ugly to beautiful, and a room
  window with its type and what each thing adds or takes away.

## Step 4: dirt and cleaning

- **Dirt** gathers from walking and work; blood, oil, chemicals and soot from
  what spills or burns. All of it is negative beauty.
- **Cleaning** is a low-priority job for anyone free.
- **A mop** (a basic cleaning item) about doubles the speed. Whoever is to clean
  first looks for one in a stockpile they can reach and takes it along.
- **A janitor role** puts cleaning first. Add it here if it stays small;
  otherwise it comes soon after, with more cleaning items.

## Step 5: relationships and traits

Six traits are in already ([reactions.md](reactions.md)): brave, cowardly,
cheerful, gloomy, cold-blooded and squeamish (`traits.ron`).

- **Friendships and grudges** grow by chatting in free time, by how well two
  people suit each other, and by events: rescue and treatment build
  friendship, insults and fights build grudges.
- **Traits:** one or two each, always shown (Cheerful, Gloomy, Tidy, Slob,
  Loner, Night Owl, Hot-headed, Glutton). They change what moves mood, who gets
  along, and which breakdown is likely. The first are likes, dislikes and
  allergies in food ([ingredients.md](ingredients.md)).
- **UI:** a person's window lists each relationship, its number and why.
- Friends and grudges now set the odds of talking someone down.
