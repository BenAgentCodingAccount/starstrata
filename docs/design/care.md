# Looking after the hurt

Code: `src/game/jobs/care/`. What counts as hurt enough comes from the numbers
bodies already use (`assets/defs/medical.ron`): below them a body mends itself.

- **Nobody has to order it.** Every half second the crew look who of the
  player's people needs something that is in stock, the most urgent first. Care
  comes before every other job, and takes people off theirs.
- **The medic is a sixth crew member** (Medicine 5). Whoever knows most about
  medicine does the caring, so with the medic down, away or possessed the next
  best steps in.
- **The walking wounded lie down** in the nearest free medical bed, else a bunk,
  and get up once there is nothing left to do for them or nothing to do it
  with. With nobody to look after them they see to themselves.
- **The collapsed** are kept alive where they lie (a stabilising medicine,
  bleeding stopped), then dragged to a medical bed, and treated there.
- **What is used:** gauze and sutures on bleeds; dressings and pills for bruises
  and burns; pills for poison and lack of air; medipens for the critical. What
  is in a medkit counts: the whole kit is fetched. No medicine is given twice
  while the first is at work. Who can't get up is fed.
- **Several at once:** whoever bleeds or is dying comes first, then the worst
  hurt. When the best carer is busy the next best helps; only an operation
  waits for the best.
- **Who is left alone:** people under orders, possessed, fighting or at a helm
  don't go to bed, nor do they look after others.
- **Surgery:** a failed or missing organ is operated on before wounds are
  dressed, one at half or worse after (`operate_from` in `surgery.ron`), on an
  operating table if one is free, else where they lie. It takes a surgical kit
  with a tool for every step, and an organ in stock where one is missing. A
  step takes three seconds; the surgeon's skill and the surface set its odds,
  as for the player. An operation begun is finished before they are moved.
- **Organ medicines** (`medicine_from`) are drawn from their bottle into a
  syringe, never enough to overdose.
- **Blood:** the pale are put in a bed beside an IV stand and hooked up to a
  bag their type can take, or to a saline drip, until they are whole again.
- Someone being treated holds still.
- A bleed too small to need gauze still sends its owner to wait in the medbay
  (`systems/crew/`).

- **What the player ordered** (replacing or taking out a part, treating every
  wound) comes after everyone who needs help; see [organs.md](organs.md).

The crew never take a part out of anyone unless told to, and don't use the
sleeper.
