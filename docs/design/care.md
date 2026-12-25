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
  and burns; pills for poison and lack of air; medipens for the critical. No
  medicine is given twice while the first is at work. Who can't get up is fed.
- **Two at once:** an urgent patient gets the next best carer when the best is
  busy; others wait their turn.
- **Who is left alone:** people under orders, possessed, fighting or at a helm
  don't go to bed, nor do they look after others.
- Someone being treated holds still.
- A bleed too small to need gauze still sends its owner to wait in the medbay
  (`systems/crew/`).

Not yet: surgery, blood and organ medicines, which the medic does next.
