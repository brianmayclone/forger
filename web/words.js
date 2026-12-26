// The few words of the page itself. The game brings its own translations.
const WORDS = {
  en: {
    save: "Save worlds as a file", load: "Load worlds", none: "There are no worlds.", damaged: "This file has no worlds of Forger, or it is damaged.",
    trial: "Test version",
    loading: "Loading the game", starting: "Starting", closed: "Forger is closed. Your worlds are saved in this browser.",
    again: "Play again", reload: "Try again", click: "Click to go on",
    other: "Forger is already open in another tab.",
    old: "This browser cannot run Forger. It needs WebGL 2 and WebAssembly with threads: a current Chrome, Edge, Firefox or Safari.",
    isolated: "The server of this page does not send the headers that Forger needs (COOP and COEP).",
    failed: "Forger has stopped because of an error.", network: "Not everything could be loaded. Is there a connection?",
    unsaved: "The browser did not save the world. Is there still room?",
    touch: { menu: "Menu", bag: "Supplies", more: "More", jump: "Jump", sneak: "Walk quietly", strike: "Strike and dig", use: "Put down and use", map: "Map", diary: "Diary", helper: "Helper", toss: "Throw away", talk: "Talk", fly: "Fly", view: "Look from outside", whistle: "Whistle", uncouple: "Uncouple", close: "Close", write: "Keyboard" },
  },
  de: {
    save: "Welten als Datei sichern", load: "Welten laden", none: "Es gibt keine Welten.", damaged: "In dieser Datei sind keine Welten von Forger, oder sie ist beschädigt.",
    trial: "Testversion",
    loading: "Das Spiel wird geladen", starting: "Es geht los", closed: "Forger ist beendet. Deine Welten sind in diesem Browser gespeichert.",
    again: "Weiterspielen", reload: "Noch einmal versuchen", click: "Klicke, um weiterzuspielen",
    other: "Forger ist schon in einem anderen Tab geöffnet.",
    old: "Forger läuft in diesem Browser nicht. Nötig sind WebGL 2 und WebAssembly mit Threads: ein aktueller Chrome, Edge, Firefox oder Safari.",
    isolated: "Der Server dieser Seite sendet die Kopfzeilen nicht, die Forger braucht (COOP und COEP).",
    failed: "Forger wurde wegen eines Fehlers beendet.", network: "Es konnte nicht alles geladen werden. Besteht eine Verbindung?",
    unsaved: "Der Browser hat die Welt nicht gespeichert. Ist noch Platz?",
    touch: { menu: "Menü", bag: "Vorräte", more: "Mehr", jump: "Springen", sneak: "Schleichen", strike: "Schlagen und graben", use: "Absetzen und benutzen", map: "Karte", diary: "Tagebuch", helper: "Helfer", toss: "Wegwerfen", talk: "Sprechen", fly: "Fliegen", view: "Von außen sehen", whistle: "Pfeifen", uncouple: "Abkuppeln", close: "Schließen", write: "Tastatur" },
  },
  fr: {
    save: "Enregistrer les mondes", load: "Charger des mondes", none: "Il n’y a pas de mondes.", damaged: "Ce fichier ne contient pas de mondes de Forger ou il est endommagé.",
    trial: "Version de test",
    loading: "Chargement du jeu", starting: "C’est parti", closed: "Forger est fermé. Tes mondes sont enregistrés dans ce navigateur.",
    again: "Rejouer", reload: "Réessayer", click: "Clique pour continuer",
    other: "Forger est déjà ouvert dans un autre onglet.",
    old: "Ce navigateur ne peut pas lancer Forger. Il faut WebGL 2 et WebAssembly avec threads : un Chrome, Edge, Firefox ou Safari récent.",
    isolated: "Le serveur de cette page n’envoie pas les en-têtes nécessaires à Forger (COOP et COEP).",
    failed: "Forger s’est arrêté à cause d’une erreur.", network: "Tout n’a pas pu être chargé. Y a-t-il une connexion ?",
    unsaved: "Le navigateur n’a pas enregistré le monde. Reste-t-il de la place ?",
    touch: { menu: "Menu", bag: "Provisions", more: "Plus", jump: "Sauter", sneak: "Marcher doucement", strike: "Frapper et creuser", use: "Poser et utiliser", map: "Carte", diary: "Journal", helper: "Aide", toss: "Jeter", talk: "Parler", fly: "Voler", view: "Vue extérieure", whistle: "Sifflet", uncouple: "Dételer", close: "Fermer", write: "Clavier" },
  },
  it: {
    save: "Salva i mondi in un file", load: "Carica mondi", none: "Non ci sono mondi.", damaged: "Questo file non contiene mondi di Forger o è danneggiato.",
    trial: "Versione di prova",
    loading: "Caricamento del gioco", starting: "Si parte", closed: "Forger è chiuso. I tuoi mondi sono salvati in questo browser.",
    again: "Gioca ancora", reload: "Riprova", click: "Fai clic per continuare",
    other: "Forger è già aperto in un’altra scheda.",
    old: "Questo browser non può eseguire Forger. Servono WebGL 2 e WebAssembly con thread: un Chrome, Edge, Firefox o Safari aggiornato.",
    isolated: "Il server di questa pagina non invia le intestazioni necessarie a Forger (COOP e COEP).",
    failed: "Forger si è fermato per un errore.", network: "Non è stato possibile caricare tutto. C’è una connessione?",
    unsaved: "Il browser non ha salvato il mondo. C’è ancora spazio?",
    touch: { menu: "Menu", bag: "Scorte", more: "Altro", jump: "Salta", sneak: "Cammina piano", strike: "Colpisci e scava", use: "Posa e usa", map: "Mappa", diary: "Diario", helper: "Aiutante", toss: "Getta", talk: "Parla", fly: "Vola", view: "Vista esterna", whistle: "Fischio", uncouple: "Sgancia", close: "Chiudi", write: "Tastiera" },
  },
};

export const language = (new URLSearchParams(location.search).get("lang") ?? navigator.language).slice(0, 2).toLowerCase();
export const words = WORDS[language] ?? WORDS.en;
