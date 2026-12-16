<div align="center">

<img src="assets/logo.png" alt="Logo di FumeFeat" width="128">

# FumeFeat

Guarda a che punto sei con gli achievement di tutti i tuoi giochi Steam, e gestiscili uno per uno.

</div>

FumeFeat è un programma per Windows che legge la tua libreria Steam e mostra, per ogni gioco, quanti achievement hai
sbloccato e quanto ci hai giocato. Da lì puoi aprire un gioco per sbloccarne o bloccarne gli achievement e modificarne
le statistiche.

> [!WARNING]
> Sbloccare achievement o modificare statistiche può violare i termini di Steam o del singolo gioco, e i giochi
> multiplayer possono reagire male a statistiche alterate. Usalo solo sul tuo account e a tuo rischio.

## Per iniziare

Servono Windows 10 o 11 a 64 bit e Steam avviato, con l'account collegato.

1. Compila il programma (vedi [Compilazione](#compilazione)): ottieni un solo file, `fumefeat.exe`, senza nulla da installare.
2. Mettilo in una cartella qualsiasi, tranne quella di Steam: da lì si rifiuta di partire.
3. Aprilo. La libreria si carica da sola.

## Libreria

Compaiono i giochi che possiedi e che hanno achievement o statistiche. Demo, mod e strumenti restano fuori.

- **Lista:** copertina, App ID, achievement sbloccati sul totale, percentuale e ore di gioco.
- **Griglia:** un riquadro per gioco, con sfondo, logo, nome e percentuale.
- **Platinato!** segna i giochi in cui hai sbloccato tutti gli achievement.

Puoi cercare un gioco per nome. Se non lo trovi, scrivi il suo App ID e premi **Aggiungi**: la lista mostrerà solo quel
gioco, e **Aggiorna** riporta la libreria completa.

Per aprire un gioco fai doppio clic, oppure selezionalo con le frecce e premi Invio.

## Statistiche della libreria

La pagina **Statistiche** riassume tutti i giochi della libreria:

- ore giocate, giochi platinati, achievement sbloccati e media di completamento dei giochi iniziati;
- i dieci giochi più giocati;
- quanti giochi hai in ogni fascia di completamento, da 0% a 100%;
- gli achievement sbloccati in ogni anno.

I dati vengono dai file che Steam tiene sul PC. Le ore contano solo i giochi in libreria, quindi il totale può essere più
basso di quello dell'account.

## Gestire un gioco

Ogni gioco si apre in una finestra propria, con due schede.

**Achievement.** Spunta quelli da sbloccare, togli la spunta a quelli da bloccare. Puoi filtrarli per stato, nome o
descrizione. **Blocca tutti**, **Inverti** e **Sblocca tutti** agiscono solo su quelli visibili in quel momento.

**Statistiche.** I valori si modificano dopo aver spuntato la casella di conferma.

Gli achievement evidenziati in rosso e le statistiche segnate come protette non si possono modificare.

Nulla arriva a Steam finché non premi **Salva su Steam**. Il numero sul pulsante indica quante modifiche sono in sospeso,
comprese quelle nascoste dai filtri.

> [!IMPORTANT]
> **Ricarica** e la chiusura della finestra scartano le modifiche non salvate, senza chiedere conferma.
> **Azzera statistiche…** non si può annullare: prima di procedere chiede più conferme, e se azzerare anche gli achievement.

## Lingua e tema

L'interfaccia è in inglese o in italiano, con tema chiaro o scuro; al primo avvio è in inglese e segue il tema di Windows.
I nomi di giochi e achievement seguono invece la lingua di Steam. Lingua, tema e vista scelta vengono salvati in
`%APPDATA%\FumeFeat`.

## Se qualcosa non va

| Problema | Cosa fare |
|---|---|
| "Steam non è in esecuzione" | Avvia Steam, accedi e riapri FumeFeat. Se il gioco arriva dalla Condivisione familiare, può essere bloccato perché chi lo condivide sta giocando. |
| Un gioco non mostra la percentuale | Steam non ha ancora i suoi dati su questo PC. |
| Un riquadro della griglia è senza immagine | Steam non fornisce immagini per quel gioco: succede con alcune versioni di prova. |

## Compilazione

Servono Rust 1.95 o successivo e gli strumenti di compilazione C++ di Visual Studio con il Windows SDK.

```powershell
cargo build --release   # crea target\release\fumefeat.exe
cargo test
```

## Come funziona

FumeFeat carica `steamclient64.dll` dalla cartella di Steam e usa le stesse interfacce del client. Steam lega ogni
processo a un solo gioco: per questo `fumefeat.exe` apre la libreria, mentre `fumefeat.exe <appid>` apre la finestra di
quel gioco in un processo separato.

L'elenco dei giochi, i progressi e quasi tutte le immagini della griglia vengono dai file locali di Steam. Dai server di
Steam si scaricano le copertine della lista, le icone degli achievement e le immagini che mancano in locale. Solo se la
cache di Steam non è leggibile, l'elenco dei giochi arriva da `gib.me`.

| File in `src/` | Contenuto |
|---|---|
| `main.rs` | avvio e scelta della finestra da aprire |
| `picker.rs` | libreria, a lista e a griglia |
| `stats.rs` | pagina Statistiche e grafici |
| `manager.rs` | finestra di un gioco |
| `progress.rs` | progressi, date di sblocco e ore di gioco |
| `steam.rs` | chiamate a `steamclient64.dll` |
| `schema.rs`, `kv.rs` | lettura dei file di Steam |
| `net.rs` | caricamento delle immagini e download |
| `theme.rs` | font, colori, icone e cambio di tema |
| `settings.rs`, `i18n.rs` | preferenze e lingua |
| `platform.rs` | funzioni di Windows |

## Crediti e licenza

FumeFeat è una versione modificata e riscritta in Rust di
[Steam Achievement Manager](https://github.com/gibbed/SteamAchievementManager) di gibbed; non è il software originale.
È distribuito con licenza MIT (vedi [LICENSE](LICENSE)); il software originale è distribuito con [licenza zlib](assets/licenses/SteamAchievementManager.txt).

Il font è [Figtree](https://github.com/erikdkennedy/figtree), con licenza [OFL](assets/licenses/Figtree-OFL.txt).

FumeFeat non è affiliato a Valve né a Steam.
