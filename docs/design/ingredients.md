# Food, plants and medicine as ingredients

Settled with the maintainer on 2026-12-27 and **not built**: this is what the
crafting system ([crafting-choices.md](crafting-choices.md)) has to have room
for. Food as it is now is in [food.md](food.md), farming in
[farming.md](farming.md).

## A finished meal

Four stats and its allergens.

| Stat | From | Does |
|---|---|---|
| Energy | carbs × 4, protein × 4, fat × 9 kcal a gram | how much hunger it takes away |
| Fullness | protein, fibre and water up, fat down | how long until they want to eat again |
| Nourishment | protein, vitamins, fibre | healing; health over time, later |
| Taste | the five flavours, by slot | the mood it gives |

Fullness follows Holt's satiety index (1995), where water, fibre and protein
went with feeling full, and fat and tastiness against it.

## What an ingredient is like

Fixed for each crop, as hardness is for a metal. **Freshness is not one of them**:
it changes with time, and belongs with refrigeration, if that comes.

- **Nutrients:** carbs, protein, fat, fibre, vitamins. The rest is water.
- **Flavours:** sweet, sour, savoury, bitter, heat.

## Taste

A recipe says how much each flavour of each slot counts, adding up to 100%. The
soy in a chilli stew is not asked to be hot; the chilli is.

    CHILLI STEW   soy: savoury 35%    tomato: savoury 15%, sour 12%, sweet 5%
                  chilli: heat 30%, bitter 3%

With ordinary ingredients that comes to about 65. Better crops and a better
cook raise it. The mood after a meal goes by its Taste, not by a class of meal:
"had a good meal", "had a great meal".

## Plants

Three measures from 1 to 10, and a grade, which is their average.

| Measure | Set by | Raises |
|---|---|---|
| Sugar content (Brix) | light | Taste |
| Dry matter | water and warmth | Energy, Nourishment |
| Active compounds | tending on time | Nourishment, Heat, a drug's strength |

- **From whole steps only**, no luck: the farmer's level in bands (0-1, 2-3, 4-5,
  6-7, 8-9, 10) by how well it was cared for. Same level and same care give the
  same crop, so harvests pile together. What falls between rounds in the
  player's favour.

  | Farming | neglected | some trouble | perfect care |
  |---|---|---|---|
  | 0-1 | 1 | 2 | 3 |
  | 2-3 | 2 | 3-4 | 5 |
  | 4-5 | 3 | 4-5 | 6-7 |
  | 6-7 | 4 | 6 | 8 |
  | 8-9 | 5 | 7 | 9 |
  | 10 | 6 | 8 | 10 |

- **Every harvest keeps its numbers.** Different ones are different piles.
- **Later:** seed varieties, passed on from the best plants.

## Traits

The first of the traits planned in [mood.md](mood.md), rolled when someone is
made, each with a chance of 5%: a strong like (a flavour), a strong dislike (a
flavour), an allergy (soy, wheat and so on).

- One allergy in a hundred is severe. The others are a nuisance, not a danger.
- They know what they are allergic to and don't eat it by themselves. Being
  served it is a bad mood.

## A finished drug

| Stat | Does |
|---|---|
| Strength | heals more a second |
| Staying power | is used up slower at the same healing |
| Fast action | is used up quicker, but heals so much faster that it is more in total |
| Side effects | less harm, and a higher overdose limit |

Staying power and Fast action both only help, and add to each other: twice the
first lasts twice as long; twice the second lasts half as long at three times
the healing; both last as long as a plain one at three times the healing. An
ingredient has active compounds, purity, how fast it is taken up, and toxicity.
How drugs get on with each other is left out.
