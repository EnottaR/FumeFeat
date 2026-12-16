<div align="center">

<img src="assets/logo.png" alt="Logo di FumeFeat" width="128">

# FumeFeat

Tieni traccia e gestisci i tuoi achievement di Steam

</div>

FumeFeat legge la tua libreria Steam e mostra quanti achievement hai sbloccato.
Puoi aprire un gioco per sbloccarne o bloccarne gli achievement e modificare le statistiche.

> [!Warning]
> Sbloccare achievement o la modifica delle statistiche può violare i termini di Steam o del singolo gioco, e i giochi
> multiplayer possono reagire male a statistiche alterate. Usalo a tuo rischio.

## Per iniziare

Windows 10 o 11 a 64 bit e Steam avviato con account collegato.

1. Compila il programma (vedi [Compilazione](#compilazione)): genera `fumefeat.exe`.
2. Posizionalo dove vuoi, NON nella cartella di Steam.
3. Avvialo e se hai fatto tutto correttamente vedrai la tua libreria.

## Libreria

La tua libreria completa con i giochi che possiedi e che hanno achievement o statistiche.

Puoi cercare un gioco per nome. Se non lo trovi, scrivi il suo ID e premi **Aggiungi**: la lista mostrerà solo quel
gioco, e **Aggiorna** riporta la libreria completa.

Per avviare il gioco fai doppio clic, o selezionalo e premi Invio.

## Statistiche

La pagina **Statistiche** riassume tutti i giochi della libreria:

- ore giocate, giochi platinati, achievement sbloccati e media di completamento dei giochi iniziati;
- i tuoi dieci giochi più giocati;
- quanti giochi hai per fascia di completamento;
- gli achievement sbloccati per ogni anno di attività dell'account.

N.B. I dati vengono dai file che Steam tiene sul PC. Le ore contano solo i giochi in libreria, quindi il totale può essere più
basso di quello dell'account.

## Gestire un gioco

**Achievement.** Spunta quelli da sbloccare, togli la spunta a quelli da bloccare. Puoi filtrarli per stato, nome o
descrizione. **Blocca tutti**, **Inverti** e **Sblocca tutti** agiscono solo su quelli visibili in quel momento.

**Statistiche.** I valori si modificano dopo aver spuntato la casella di conferma.

Gli achievement evidenziati in rosso e le statistiche segnate come protette NON SONO MODIFICABILI.

Steam non registra nulla se non premi prima **Salva su Steam**. Un numero sul pulsante indica quante modifiche sono in sospeso,
comprese quelle nascoste dai filtri.

> [!IMPORTANT]
> **Ricarica** e la chiusura della finestra scartano le modifiche non salvate, senza chiedere conferma.
> **Azzera statistiche…** non si può annullare: prima di procedere chiede più conferme, e se azzerare anche gli achievement.

## Lingua

L'interfaccia è in inglese o in italiano. I nomi di giochi e achievement seguono invece la lingua di Steam.
La lingua, tema e vista scelta vengono salvati in
`%APPDATA%\FumeFeat`.

## Se riscontri errori

| Avviso | Soluzione |
|---|---|
| "Steam non è in esecuzione" | Chiudi FumeFeat, avvia Steam, accedi e riapri FumeFeat. Se il gioco arriva dalla Condivisione familiare può essere bloccato perché chi lo condivide sta giocando. |
| Un gioco non mostra la percentuale | Steam non ha ancora dati sul tuo PC. |
| Un riquadro della griglia è senza immagine | Steam non fornisce immagini per quel gioco: questo può succedere con demo e promo. |

## Compilazione

Rust 1.95 o successivo e gli strumenti per compilazione C++ di Visual Studio con Windows SDK.

```powershell
cargo build --release   # crea target\release\fumefeat.exe
cargo test
```

## Come funziona

FumeFeat carica `steamclient64.dll` dalla cartella di Steam e usa le interfacce del client. Steam lega ogni
processo a un solo gioco: per questo motivo `fumefeat.exe` apre la libreria, mentre `fumefeat.exe <appid>` apre la finestra di
quel gioco in un processo separato.

L'elenco dei giochi, i progressi e quasi tutte le immagini della griglia vengono dai file locali di Steam. Dai server di
Steam si scaricano le copertine della lista, le icone degli achievement e le immagini che mancano in locale. Solo se la
cache di Steam non è leggibile l'elenco arriva da `gib.me`.

| File in `src/` | Contenuto |
|---|---|
| `main.rs` | avvio e scelta della finestra da aprire |
| `picker.rs` | libreria, a lista e a griglia |
| `stats.rs` | pagina Statistiche e grafici |
| `manager.rs` | finestra gioco |
| `progress.rs` | progressi, date di sblocco e ore di gioco |
| `steam.rs` | chiamate a `steamclient64.dll` |
| `schema.rs`, `kv.rs` | lettura dei file di Steam |
| `net.rs` | caricamento delle immagini e download |
| `theme.rs` | font, colori, icone e cambio di tema |
| `settings.rs`, `i18n.rs` | preferenze e lingua |
| `platform.rs` | funzioni Windows |

## Crediti e licenza

FumeFeat è una versione modificata e riscritta in Rust di
[Steam Achievement Manager](https://github.com/gibbed/SteamAchievementManager) di gibbed.
È distribuito con licenza MIT (vedi [LICENSE](LICENSE)); il software originale è distribuito con [licenza zlib](assets/licenses/SteamAchievementManager.txt).

Il font utilizzato è [Figtree](https://github.com/erikdkennedy/figtree), con licenza [OFL](assets/licenses/Figtree-OFL.txt).

FumeFeat non è affiliato a Valve né a Steam.
