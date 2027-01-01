// A crew call made inside one of our games ("/ekip çağır" on the server): what the caller waits
// for. Games are named as on the server; "için" keeps any suffix off their names.
export const trCrewGame = {
  calls: "{{name}}, {{game}} için çağırıyor",
  where: "Projects'te {{game}}",
  mode: {
    hunger_games: "Açlık Oyunları",
    murder_mystery: "Murder Mystery",
    bedwars: "Bed Wars",
    disasters: "Disasters",
    pixel_strike: "Pixel Strike",
    skyblock: "SkyBlock",
    survival: "Survival",
  },
};
