# FumeFeat

Gestore di achievement Steam, riscritto in Rust a partire da
[Steam Achievement Manager](https://github.com/gibbed/SteamAchievementManager) di gibbed.
Questa è una versione modificata e riscritta, non il software originale.

Un solo eseguibile sostituisce i tre file originali:

| Originale (.NET 4.8, 32 bit) | FumeFeat (Rust, 64 bit)         |
|------------------------------|---------------------------------|
| `SAM.Picker.exe`             | `fumefeat.exe` (senza argomenti) |
| `SAM.Game.exe <appid>`       | `fumefeat.exe <appid>`          |
| `SAM.API.dll`                | moduli `steam`, `kv`, `schema`  |

Il gestore di un gioco gira in un processo separato, come nell'originale: Steam lega un processo a un solo App ID.

## Requisiti

- Windows 10/11 a 64 bit, con Steam avviato e l'account collegato.
- Per compilare: Rust stabile 1.95 o successivo (`rustup update`).

## Compilazione

```powershell
cargo build --release
# risultato: target\release\fumefeat.exe
```

Non serve altro: nessuna DLL da distribuire, nessun runtime .NET. Il programma carica `steamclient64.dll`
dalla cartella di installazione di Steam (letta dal registro) e rifiuta di partire se lo si avvia da lì.

## Funzioni

Scelta del gioco:
- legge l'elenco dalla cache locale di Steam (`appcache/appinfo.vdf`) e mostra solo i giochi posseduti con achievement o statistiche;
  se la cache non è leggibile, scarica l'elenco da `https://gib.me/sam/games.xml` (lento; se fallisce, mostra Spacewar, 480);
- vista a lista o a griglia (la scelta viene ricordata) e ricerca per nome; demo, mod e strumenti non compaiono;
- nella griglia ogni gioco ha sfondo e logo, presi dalla cache di Steam o dallo store, con la percentuale o "Platinato!";
- pagina Statistiche: ore totali, giochi platinati, achievement sbloccati, media di completamento, giochi più giocati,
  distribuzione del completamento e achievement per anno;
- per ogni gioco, barra con percentuale e numero di achievement sbloccati e ore di gioco, oppure "Platinato!" se completo
  (dati letti dai file locali di Steam);
- aggiunta manuale tramite App ID;
- doppio clic o Invio per aprire il gestore.

Gestione di un gioco:
- achievement con icona, descrizione e data di sblocco; sblocca, blocca, inverti, filtri "solo bloccati/sbloccati" e ricerca;
- gli achievement protetti (gestiti dal server) sono evidenziati in rosso e non si possono modificare;
- "Salva su Steam" applica tutte le modifiche in sospeso, anche quelle nascoste dai filtri (il contatore sul pulsante dice quante sono).

## Differenze rispetto all'originale

- Solo 64 bit (`steamclient64.dll`); l'originale era a 32 bit (`steamclient.dll`).
- Le modifiche agli achievement restano in memoria quando cambi filtro; nell'originale si perdevano.
- Le statistiche dei giochi non si possono modificare né azzerare: scelta voluta, per prudenza.
- Interfaccia in inglese (predefinita) o italiano, con un menu a tendina in entrambe le finestre, e modalità
  scura o chiara (all'inizio segue Windows). Le scelte sono salvate in `%APPDATA%\FumeFeat`; le finestre già aperte
  le leggono al riavvio. I nomi di giochi e
  achievement seguono invece la lingua di Steam.

## Struttura

```
src/
  main.rs      avvio, scelta tra picker e gestore, errori iniziali
  i18n.rs      lingua dell'interfaccia: macro `tr!` e menu con le bandiere
  settings.rs  preferenze salvate su disco e tema scuro/chiaro
  platform.rs  registro di Windows, SetDllDirectory, MessageBox (dichiarati a mano, senza crate)
  steam.rs     caricamento di steamclient64.dll e chiamate alle interfacce C++ via vtable
  kv.rs        lettore del formato KeyValues, binario e testuale
  schema.rs    achievement da appcache/stats/UserGameStatsSchema_<appid>.bin
  progress.rs  achievement sbloccati e ore di gioco dai file locali di Steam, in un thread separato
  net.rs       download dell'elenco giochi e delle immagini in thread separati
  picker.rs    finestra di scelta del gioco (lista e griglia)
  stats.rs     pagina delle statistiche e relativi grafici
  theme.rs     aspetto comune: font, colori del logo, badge del platino
  manager.rs   finestra di gestione degli achievement
```

Il font è [Figtree](https://github.com/erikdkennedy/figtree) (licenza OFL, `assets/licenses/Figtree-OFL.txt`), incluso nell'eseguibile.
`build.rs` assegna all'eseguibile l'icona `assets/logo.ico`; serve il Windows SDK, già richiesto dalla toolchain MSVC.

## Test

```
cargo test                                            # parser KeyValues/schema, games.xml, avanzamento
RUSTFLAGS="--cfg fumefeat_check_windows" cargo check  # controlla il codice Windows anche da Linux/macOS
```

## Avvertenza

Sbloccare achievement può violare i termini di Steam o del singolo gioco. Usalo sui tuoi account e a tuo rischio.

## Licenza

FumeFeat è distribuito con licenza MIT (`LICENSE`). Licenze di terze parti in `assets/licenses/`.
