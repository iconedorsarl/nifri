<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-logo-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-logo-light.png">
    <img src="assets/nifri-logo-light.png" alt="Nifri" width="320">
  </picture>
</h1>

English version: [README.en.md](README.en.md)

<p align="center">
  <a href="https://github.com/iconedorsarl/nifri/actions/workflows/ci.yml"><img src="https://github.com/iconedorsarl/nifri/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="Licence : MIT"></a>
  <img src="https://img.shields.io/badge/Windows-x64-0078D4" alt="Windows x64">
</p>

<p align="center"><b>L'alternative open source à OpenAI Skydive. Vous parlez, il clique.</b></p>

<p align="center">
  <img src="assets/nifri-hook-talk-small.gif" alt="Une vraie exécution sous Windows : la fenêtre de Nifri s'ouvre, le compagnon de Nifri réfléchit, vole jusqu'à une fenêtre de liste de courses, y tape lait, œufs, pain et café, puis indique que la tâche est terminée." width="600">
</p>

Nifri est un agent d'écran pour Windows. Vous écrivez ce que vous voulez faire. Nifri regarde l'écran, puis clique et tape dans vos applications à votre place. Il fonctionne avec le modèle de votre choix : OpenAI, Anthropic, Google Gemini, OpenRouter, DeepSeek, ou un modèle qui tourne sur votre propre PC. Il vous demande votre accord avant toute action irréversible. Appuyez deux fois sur Échap pour l'arrêter.

Pour l'instant, Nifri n'est publié que pour Windows. Les clients macOS et Linux se trouvent dans ce dépôt, mais ne sont pas publiés ([Autres plateformes](#autres-plateformes)).

## Installation

1. Téléchargez `Nifri-windows-x64.msi` depuis la [page des versions](https://github.com/iconedorsarl/nifri/releases) (Windows 64 bits).
2. Lancez-le. L'installateur **n'est pas encore signé**. Windows SmartScreen vous prévient donc qu'il vient d'un éditeur inconnu. Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**. Si vous préférez éviter cela, [compilez-le depuis les sources](#compiler-depuis-les-sources-sous-windows).
3. Ouvrez **Nifri** depuis le menu Démarrer.

Le MSI s'installe dans `C:\Program Files\Nifri`. Il contient l'application (`bin\nifri-app.exe`), un client en ligne de commande (`bin\nifri-windows.exe`) et le cerveau, qui planifie les étapes (Python, inclus : rien d'autre à installer). L'application démarre le cerveau toute seule pour chaque tâche et l'arrête à la fin de la tâche. Une seconde entrée du menu Démarrer, **Nifri (terminal)**, demande les tâches dans une console et les exécute en simulation. Pour désinstaller : Paramètres > Applications.

## Premier lancement

Nifri a besoin d'un modèle. En attendant d'en configurer un, utilisez le modèle de démonstration hors ligne, `fake:demo`. Il suit un scénario écrit à l'avance. Il ne demande ni clé ni réseau, et rien ne quitte votre PC.

Créez `%USERPROFILE%\.config\nifri\config.toml` avec une seule ligne :

```toml
provider = "fake:demo"
```

Ou bien définissez la variable d'environnement utilisateur `NIFRI_PROVIDER` à `fake:demo`. Ouvrez ensuite Nifri, gardez le mode **Simulation**, écrivez n'importe quoi et appuyez sur Entrée. Nifri planifie quelques étapes et montre où il cliquerait, sans rien cliquer.

**Ajouter un vrai modèle.** Indiquez le modèle dans `config.toml` et sa clé dans une variable d'environnement utilisateur. Par exemple, pour le modèle par défaut via OpenRouter :

```toml
provider = "openrouter:anthropic/claude-haiku-5.5"
```

```powershell
setx OPENROUTER_API_KEY "sk-or-..."
```

Fermez Nifri et rouvrez-le pour que son cerveau voie la nouvelle variable. Autres clés : `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `DEEPSEEK_API_KEY` ([Modèles](#modèles)). Nifri lit les clés dans l'environnement au moment d'appeler le fournisseur. Il ne les écrit jamais dans un fichier ni dans un journal. S'il manque la clé, la première étape affichée dans la fenêtre de Nifri indique quelle variable définir.

## L'application

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-readme-hero-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-readme-hero-light.png">
    <img src="assets/nifri-readme-hero-light.png" alt="Nifri sous Windows. À gauche, une fenêtre de liste de courses : le compagnon de Nifri s'est arrêté sur son champ de texte, avec une étiquette qui demande s'il doit taper lait, œufs, pain et café. À droite, la fenêtre de Nifri en mode Arrière-plan, qui travaille dans l'application PowerShell, liste ses étapes et pose la même question avec deux boutons pour refuser ou accepter.">
  </picture>
</p>

- **Demander.** Pendant que Nifri tourne, **Ctrl+Espace** fait passer sa fenêtre au premier plan, quelle que soit l'application active. Écrivez ce que vous voulez dans le champ « Demandez quelque chose à Nifri » (par exemple « Ajoutez du lait, des œufs, du pain et du café à ma liste de courses ») et appuyez sur Entrée. L'application Windows ne prend que des demandes écrites. Elle n'a pas encore d'entrée vocale.
- **Suivre.** Nifri décrit chaque étape en mots simples au moment où elle se déroule. La liste se termine par « Terminé » ou par ce qui n'a pas marché.
- **Le compagnon.** Le logo de Nifri vole jusqu'à l'endroit où Nifri va agir, avec une étiquette : « Réflexion », « En cours », « En attente de vous », « Terminé » ou « Erreur ».
- **Répondre.** Avant d'envoyer votre écran pour la première fois à un modèle hébergé, Nifri vous demande votre accord (**Partager** / **Pas maintenant**). Avant une étape risquée, il demande encore (**Oui, vas-y** / **Non**), avec un compte à rebours. Voir [Sécurité](#sécurité).
- **Arrêter.** Appuyez **deux fois sur Échap**, ou sur le bouton d'arrêt dans le champ. Le bas de la fenêtre le rappelle : « Échap deux fois arrête tout. Toucher la souris met en pause. »
- **Langue.** L'application est en français. Pour l'anglais, lancez `nifri-app.exe --lang en` ou définissez la variable d'environnement `NIFRI_LANG=en`. Le cerveau que l'application démarre répond dans la même langue.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-app-window-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-app-window-light.png">
    <img src="assets/nifri-app-window-light.png" alt="La fenêtre de Nifri après une tâche terminée en mode Arrière-plan : la demande d'ajouter du lait, des œufs, du pain et du café à la liste de courses, puis les étapes. Rien ne part vers un service hébergé, vous avez accepté de partager votre écran pour cette tâche, Nifri annonce qu'il ajoute les articles, clique en 320, 160, tape la liste, puis indique que c'est terminé." width="290">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-app-confirm-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-app-confirm-light.png">
    <img src="assets/nifri-app-confirm-light.png" alt="La fenêtre de Nifri en attente d'une réponse : une boîte de confirmation demande s'il doit taper la liste de courses, précise que l'action est irréversible et combien de secondes Nifri attend, avec deux boutons pour refuser ou accepter." width="290">
  </picture>
</p>

### Modes

Choisissez un mode sous le champ de texte. La Simulation est le mode par défaut.

<p align="center">
  <img src="assets/nifri-feature-modes.png" alt="Trois modes. La simulation montre ce que Nifri ferait et ne clique sur rien. L'arrière-plan travaille dans l'application visée et votre pointeur ne bouge jamais. Le guide montre et explique, et Nifri ne clique pas. Échap deux fois arrête tout, quel que soit le mode.">
</p>

| Mode | Ce qu'il fait | Votre pointeur |
|---|---|---|
| Simulation | Planifie les étapes et montre au compagnon où il agirait. Ne clique et ne tape rien. | intact |
| Arrière-plan | Travaille dans l'application choisie dans la liste **App**, par UI Automation (appuyer, donner le focus, saisir du texte) ou par des entrées envoyées à la seule fenêtre de cette application. Seules les fenêtres de cette application sont capturées et envoyées au modèle. | ne bouge jamais |
| Guide | Montre le bon endroit avec une étiquette. Peut entourer, surligner ou tracer une flèche. Ne clique et ne tape jamais : dans ce mode, le client refuse toute commande d'action. | ne bouge jamais |

Le mode Pilotage (votre vraie souris et votre vrai clavier) existe dans le cerveau, mais n'est pas proposé sous Windows : l'application et le client en ligne de commande le refusent tous les deux.

<p align="center">
  <img src="assets/nifri-app-states-light.png" alt="Le compagnon de Nifri dans trois états : arrêté en orange en attendant votre réponse à une confirmation, en cours d'action, puis terminé.">
</p>

## Sécurité

- **Simulation par défaut.** Rien n'est cliqué ni tapé tant que vous ne choisissez pas Arrière-plan.
- **Accord avant de partager votre écran.** La première fois qu'une tâche doit envoyer des images de l'écran à un service hébergé, Nifri nomme ce service et vous demande votre accord. « Pas maintenant » n'envoie rien. Votre réponse est enregistrée dans `%USERPROFILE%\.nifri\client-consent.json`. Un nouveau service redemande.
- **Accord avant toute action irréversible.** Envoyer un message ou un e-mail, supprimer, acheter ou payer, saisir des identifiants, taper plusieurs lignes, fermer une fenêtre ou quitter une application : tout cela attend **Oui, vas-y**. Sans réponse avant la fin du compte à rebours, c'est non. Ces vérifications tournent dans du code sur votre PC, pas dans le modèle.
- **Échap deux fois arrête tout.** Appuyez deux fois en moins d'une seconde. Si une fenêtre lancée en administrateur a le focus, Échap peut ne pas parvenir à Nifri : cliquez d'abord sur une autre fenêtre.
- **Vous avez la priorité.** Si vous touchez la souris ou le clavier pendant que Nifri travaille, il se met en pause.
- **Nifri n'apparaît pas dans ses propres images.** La fenêtre de Nifri et le compagnon sont masqués dans les captures d'écran que voit le modèle.
- **Les mots de passe restent à l'écart.** Le contenu des champs de mot de passe n'est jamais lu ni envoyé.
- **Aucune télémétrie.** Rien n'est envoyé aux auteurs de Nifri. Les images ne partent que vers le fournisseur de modèle que vous choisissez. Si cela ne vous convient pas, utilisez un modèle local.

Signalez les failles de sécurité en privé : voir [SECURITY.md](SECURITY.md).

## Ce qui quitte votre ordinateur

Pendant une tâche, Nifri envoie au modèle choisi :

| Quoi | Quand |
|---|---|
| Des images de l'écran : tout l'écran en Simulation et en Guide, seulement les fenêtres de l'application choisie en Arrière-plan | À chaque étape de planification |
| Le texte de votre demande | Avec chaque tâche |
| Le texte d'accessibilité (noms des boutons et des champs) de l'application où il travaille, jamais les champs de mot de passe | À chaque étape de planification |

L'application Windows n'envoie aucun son. Avec un modèle local (Ollama, LM Studio, vLLM) et le modèle de décision hors ligne (`local`, celui par défaut sous Windows, sauf si vous en indiquez un autre dans la configuration), rien ne quitte votre PC. La première étape affichée dans la fenêtre de Nifri indique toujours où part votre écran (pour un modèle local, elle indique que rien ne part vers un service hébergé). Le détail par fournisseur : [Ce qui quitte votre ordinateur](https://iconedorsarl.github.io/nifri/what-leaves-your-computer/).

## Modèles

Une seule chaîne `vendor:model` choisit le planificateur, dans `config.toml` (`provider = "..."`) ou dans `NIFRI_PROVIDER`.

| Chaîne du fournisseur | Utilise | Clé |
|---|---|---|
| `openrouter:<model id>` | n'importe quel modèle d'OpenRouter, par exemple `openrouter:anthropic/claude-haiku-5.5` (celui par défaut) | `OPENROUTER_API_KEY` |
| `openai:<model>` | l'API Responses d'OpenAI, en flux continu | `OPENAI_API_KEY` |
| `anthropic:<model>` | l'API Messages d'Anthropic, en flux continu | `ANTHROPIC_API_KEY` |
| `gemini:<model>` | Google Gemini, en flux continu | `GEMINI_API_KEY` |
| `gemini-computer-use:<model>` | Gemini Computer Use, actions converties en commandes | `GEMINI_API_KEY` |
| `deepseek:<model>` | DeepSeek Chat Completions, par exemple `deepseek:deepseek-flash` (`deepseek-v4-pro` ne lit pas les images) | `DEEPSEEK_API_KEY` |
| `ollama:<model>`, `lmstudio:<model>`, `vllm:<model>`, `openai-compatible:<model>` | un serveur local ou auto-hébergé | aucune, ou `OPENAI_COMPATIBLE_API_KEY` |
| `chatgpt:` ou `chatgpt:<model>` | votre abonnement ChatGPT, sans clé d'API, via la CLI Codex que vous avez installée et où vous êtes connecté (`codex login`), restreinte à un seul outil qui renvoie des lignes de commande | aucune |
| `fake:demo` | la démonstration hors ligne, écrite à l'avance | aucune |

Aucun SDK de fournisseur : chaque adaptateur est un simple client HTTP. Pour lire une clé dans une variable au nom différent, utilisez `[keys]` dans `config.toml`, par exemple `anthropic = "MY_CLAUDE_KEY"`.

Le modèle de décision (`decider`) répond à des questions rapides par oui ou non (l'étape est-elle finie, est-ce risqué). Sous Windows, le cerveau utilise le vérificateur hors ligne `local`, sauf si vous en indiquez un autre dans `config.toml`, par exemple `decider = "openai:gpt-6-luna"` (API Decisions d'OpenAI) ou `decider = "structured:<provider string>"`.

**Point d'accès compatible Ollama avec une clé Bearer.** Définissez `OLLAMA_API_KEY` et indiquez l'adresse de la passerelle dans `config.toml` :

```toml
[base_urls]
ollama = "http://127.0.0.1:12345/v1"
```

Pour une passerelle sur une autre machine, utilisez HTTPS. La clé n'est envoyée qu'à cette adresse.

## Fonctionnement

<p align="center">
  <img src="assets/nifri-feature-how-it-works.png" alt="Fonctionnement de Nifri : le flux de l'écran et votre demande écrite vont à un modèle planificateur qui écrit une commande par ligne. Un modèle de décision rapide répond aux questions simples. Chaque ligne passe une barrière de sécurité puis va à l'exécutant, qui clique et tape dans vos applications Windows. De nouvelles images reviennent ensuite. Échap deux fois arrête tout. Toucher la souris ou le clavier met en pause.">
</p>

```mermaid
flowchart LR
    S[Flux de l'écran<br/>filtré sur les changements, horodaté] --> P
    R[Votre demande<br/>écrite dans la fenêtre de Nifri] --> P
    D{Modèle de décision<br/>fini ? risqué ? dépassé ?} --> P
    P[Modèle planificateur<br/>une commande par ligne] -->|chaque ligne dès qu'elle est écrite| G
    D --> G
    G[Barrière de sécurité<br/>règles, risque, confirmation] --> E[Exécutant<br/>UI Automation, touches, clics]
    E --> W[Vos applications Windows]
    W -->|nouvelles images| S
    U[Vous : Échap deux fois,<br/>souris ou clavier] -.->|arrêt ou pause| E
```

Nifri a deux parties qui communiquent par un seul WebSocket local (`ws://127.0.0.1:8765/v1/session`). Le **cerveau** (Python) planifie. Le **client** (Rust, l'application Windows) capture l'écran avec Windows.Graphics.Capture, lit UI Automation et envoie les entrées. Un cerveau démarré par l'application ne sert que cette application.

- **Un écran en continu, pas des captures au tour par tour.** Seules les images qui ont changé sont envoyées, réduites et horodatées.
- **Les commandes s'exécutent au fil de l'écriture.** Le planificateur écrit une commande par ligne (`click`, `type`, `press`, `scroll`, ...). Chaque ligne s'exécute dès qu'elle est complète, pendant que le modèle écrit la suivante.
- **Les jugements rapides passent par un modèle de décision.** Les questions par oui ou non vont à un modèle conçu pour cela, pas au planificateur.
- **Des commandes immédiates, sans modèle.** Les commandes en anglais `scroll down`, `next tab`, `zoom in`, `press ctrl+t`, `type hello`, et `again` après un défilement s'exécutent sans appel au modèle. Elles passent par la même barrière de sécurité et respectent le même mode.

Mesures de performance du cerveau : [BENCHMARKS.md](BENCHMARKS.md).

## Nifri face aux autres

<p align="center">
  <img src="assets/nifri-feature-compare.png" alt="Nifri comparé aux deux produits du tableau ci-dessous sur le code source, les modèles, les plateformes et le prix. Nifri : licence MIT, n'importe quel modèle, Windows (macOS et Linux pas encore publiés), gratuit hors coût d'utilisation de votre modèle.">
</p>

| | Nifri | OpenAI Skydive | HeyClicky |
|---|---|---|---|
| Open source | Oui, MIT | Non | Non (une ancienne version sous MIT existe) |
| Modèles | Tous : OpenAI, Anthropic, Gemini, OpenRouter, local | OpenAI uniquement | Choisis par l'éditeur |
| Plateformes | Windows (macOS et Linux pas encore publiés) | macOS | macOS et Windows |
| Prix | Gratuit, vous payez l'utilisation de votre modèle | ChatGPT Pro, à partir de 100 $ par mois | Offre gratuite, formules à 20 $ et 100 $ |

Informations sur les autres produits à jour en décembre 2026.

## Compiler depuis les sources sous Windows

Il vous faut Git, Python 3.11 ou plus récent (3.12 recommandé) et une chaîne de compilation Rust ([rustup](https://rustup.rs), MSVC).

```powershell
git clone https://github.com/iconedorsarl/nifri
cd nifri
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e ".[dev]"
cargo build --locked --release --manifest-path clients/Cargo.toml -p nifri-windows --bin nifri-app --bin nifri-windows
```

Une version compilée hors de l'installateur ne démarre pas de cerveau toute seule. Démarrez-en un d'abord et laissez-le tourner :

```powershell
.\.venv\Scripts\nifri.exe serve --provider fake:demo --decider local     # démonstration hors ligne
# ou votre modèle, avec sa clé dans l'environnement :
.\.venv\Scripts\nifri.exe serve --provider openrouter:anthropic/claude-haiku-5.5
```

Puis, dans un autre terminal :

```powershell
.\clients\target\release\nifri-app.exe
```

`nifri-app --fake` lance l'application sur une image de test et n'envoie aucune entrée. Le MSI est construit par `clients/windows/packaging/build-msi.ps1` (WiX Toolset 5).

Tests :

```powershell
.\.venv\Scripts\python.exe -m pytest -p no:cacheprovider                      # tests du cerveau
cargo test --locked --manifest-path clients/Cargo.toml -p nifri-windows        # tests du client Windows
```

## Organisation du dépôt

```
src/nifri/        le cerveau (Python) : boucle de planification, fournisseurs, barrière de sécurité, ligne de commande `nifri`
clients/windows/  l'application et le client en ligne de commande Windows (Rust) : src/gui pour l'application, packaging/ pour le MSI
clients/core/     ce que partagent tous les clients Rust : session, protocole, règles de sécurité et de confidentialité
protocol/         nifri-protocol.v1.json, le contrat d'échange entre le cerveau et les clients
tests/            tests du cerveau (hors ligne)
docs/             le site web
app/              client macOS (Swift), non publié
clients/linux/    client Linux (Rust), non publié
```

## Autres plateformes

L'application macOS (`app/`) et le client Linux (`clients/linux/`) se trouvent dans ce dépôt et passent par l'intégration continue. Ils ne sont pas publiés ni pris en charge pour l'instant. Seul le MSI pour Windows est publié.

## Pour les développeurs : la ligne de commande du cerveau

Depuis une copie des sources, la ligne de commande `nifri` (`.venv\Scripts\nifri.exe`) fait tourner le cerveau seul. Ces fonctions ne font pas partie de l'application Windows.

```powershell
nifri run --dry-run --provider fake:demo --decider local --text "hi"   # planifie sur votre vrai écran, n'envoie aucune entrée
nifri doctor                                                          # clés visibles (noms seulement), modèle, ce qu'il faut corriger
nifri doctor --ping                                                   # une courte requête à chaque fournisseur qui a une clé (peut être payant)
nifri serve                                                           # le cerveau derrière ws://127.0.0.1:8765/v1/session
nifri replay runs/                                                    # tableau des temps de la dernière exécution
```

Les notes par application sont des consignes que le modèle suit dans une seule application. Elles ne sont envoyées que lorsque cette application est la cible ou au premier plan. Jusqu'à 10 applications et 5 notes chacune, enregistrées dans `~/.nifri/app-notes.json`. Mettez `app_notes = false` dans la configuration pour ne jamais les envoyer :

```powershell
nifri notes add notepad "Write in short sentences"
nifri notes                     # les lister
nifri notes remove notepad      # ou : nifri notes clear
```

### La voix reste sur votre Mac

L'entrée vocale sert à la ligne de commande (`nifri run --voice`) et à l'application macOS non publiée, pas à l'application Windows. `--stt whisper-local` transforme la parole en texte avec un serveur Whisper sur le même ordinateur. Nifri n'envoie le son qu'à une adresse de bouclage littérale (127.0.0.1 ou ::1). Il ne suit jamais de redirection, ignore les réglages de proxy pour cet appel et n'envoie aucune clé. Le texte de votre demande part quand même vers le modèle choisi. Lancez un serveur whisper.cpp (testé avec la v1.9.5) avec `whisper-server --host 127.0.0.1 --port 8178 --inference-path /v1/audio/transcriptions -l auto -m <model>`, puis vérifiez-le avec `nifri doctor --stt whisper-local`. Pour un autre port : `NIFRI_WHISPER_LOCAL_BASE_URL=http://127.0.0.1:PORT/v1`. `--stt-language` prend un code ISO 639-1 (`es`, `fr`, `de`, `pt-BR`, ...).

### Mode en direct

Le mode en direct (aperçu, cerveau seulement) garde un modèle en temps réel connecté en permanence (`live_provider` : `gemini-live:<model>` par défaut, ou `openai-realtime:<model>`). Il vous entend, voit l'écran et agit par des appels d'outils (`act`, `find`, `check`, `say`, `task`) qui passent par la même barrière de sécurité. Il n'a rien à voir avec l'option `--live`, qui se contente de désactiver la simulation. L'application Windows ne le propose pas.

### Utilisation depuis d'autres agents (MCP)

`nifri mcp` sert MCP sur stdio. Claude Code, Codex ou Cursor peuvent ainsi observer l'écran, lancer des tâches et envoyer des commandes par la même barrière de sécurité (`claude mcp add nifri -- nifri mcp`). Pour HTTP, mettez un secret aléatoire dans `NIFRI_MCP_TOKEN` et lancez `nifri mcp --http 127.0.0.1:8766`. Chaque requête doit porter `Authorization: Bearer <token>`. Outils : `nifri_observe`, `nifri_run_task`, `nifri_task_status`, `nifri_tasks`, `nifri_act`, `nifri_decide`, `nifri_point`, `nifri_stop`, `nifri_set_mode`.

### Grammaire des commandes

```
move X Y            click X Y [left|right|middle] [xN]     double X Y
drag X1 Y1 X2 Y2    scroll X Y DX DY                        type "text"
press KEY[+KEY]     hold KEY | release KEY                  wait MS
hold mouse [left|right|middle] | release mouse
inspect X Y W H     say "short spoken reply"                done "summary"
task add "..." | task activate ID | task done ID | note "..."
point "Click the \"Apply\" button"   (pointer lane, when configured)
press #N            type #N "text"      focus #N             (accessibility element N)
open "Notepad"      open "https://example.com"               (planned in Dry-run; the Windows client cannot open apps or links yet)
point X Y ["label"] | point #N ["label"]                     (Guide mode: show, never act)
circle X Y R        arrow X1 Y1 X2 Y2   highlight X Y W H    clear   (ink on the overlay)
```

Les coordonnées sont en pixels de la capture d'écran. Le client les convertit en position à l'écran. En mode Arrière-plan, chaque tour liste aussi les éléments UI Automation de l'application visée sous la forme `#N`, et le modèle peut agir sur un élément par son numéro. Le client vérifie à nouveau l'élément juste avant d'agir et refuse s'il a changé.

Voie de pointage (facultative) : avec `NIFRI_POINTER=dexter` et `NIFRI_DEXTER_URL` qui désigne un serveur [Dexter-1](https://huggingface.co/SteelmanLabs/Dexter-1-0.8B) en marche, le planificateur peut écrire `point "Click the \"Apply\" button"`, et un petit modèle de pointage trouve la cible. Ses clics passent par la même barrière de sécurité.

## Questions fréquentes

**Faut-il une clé d'API ?** Pas pour essayer : `fake:demo` est écrit à l'avance et hors ligne, et un modèle local via Ollama ou LM Studio n'a pas besoin de clé. Pour un vrai usage, une seule clé OpenRouter donne accès à la plupart des modèles. Les clés OpenAI, Anthropic, Gemini et DeepSeek fonctionnent directement.

**Où vont mes clés ?** Vous les gardez dans vos variables d'environnement utilisateur. Le cerveau les lit au moment d'appeler le fournisseur et n'envoie chaque clé qu'au fournisseur auquel elle appartient. Les clés ne sont jamais écrites dans un fichier ni dans un journal. Si un fournisseur renvoie une clé dans un message d'erreur, elle est effacée.

**Puis-je lui parler ?** Pas encore sous Windows. L'application Windows prend des demandes écrites.

**Va-t-il prendre le contrôle de ma souris ?** Non. La Simulation n'envoie rien. L'Arrière-plan travaille dans l'application choisie pendant que votre pointeur reste en place. Le Guide se contente de montrer. Le mode Pilotage n'est pas disponible sous Windows.

**Pourquoi Windows affiche-t-il un avertissement à l'installation ?** Le MSI n'est pas encore signé, donc SmartScreen ne connaît pas l'éditeur. L'installateur est construit sur GitHub Actions à partir des sources étiquetées de ce dépôt.

**Et macOS ou Linux ?** Pas publiés pour l'instant. Le code se trouve dans `app/` et `clients/linux/`.

## Feuille de route

- Un MSI signé.
- L'entrée vocale dans l'application Windows.
- L'ouverture d'applications, de dossiers et de liens depuis le client Windows.
- D'autres fournisseurs et d'autres modèles de décision.

## Contribuer

Les contributions sont les bienvenues. Les tests tournent hors ligne, sans réseau ni vraies entrées. Lisez [CONTRIBUTING.md](CONTRIBUTING.md) pour l'installation et pour les règles qui permettent de lancer Nifri sans risque sur la machine des gens.

**Comment nous examinons les contributions.** Chaque modification est relue par le mainteneur avant d'être intégrée. Depuis le 15 décembre 2026, les pull requests externes ne sont pas fusionnées telles quelles : nous reportons la modification dans notre propre arborescence avec ses tests, nous citons la pull request dans le commit et nous ajoutons son auteur comme coauteur. Rien n'est intégré si `make ci` échoue (tous les tests hors ligne, recherche de secrets, audit des dépendances, règles des workflows). La barrière de sécurité demande toujours votre accord avant un envoi, une suppression, un achat, un paiement ou la saisie d'identifiants, et l'absence de réponse vaut refus. Détails dans [CONTRIBUTING.md](CONTRIBUTING.md#how-we-review-contributions).

## Licence

MIT. Voir [LICENSE](LICENSE).

Les contributeurs précédents conservent leurs droits d'auteur, listés dans [LICENSE](LICENSE). La table des touches et la correspondance des entrées pour Windows viennent du portage Windows de la copie [aievolutionpl/Voice-control-agent](https://github.com/aievolutionpl/Voice-control-agent) (MIT).

La voie de pointage facultative utilise [Dexter-1 0.8B](https://huggingface.co/SteelmanLabs/Dexter-1-0.8B) de Steelman Labs, dont le modèle et le [code du serveur](https://github.com/Steelman-Labs/dexter) sont sous licence Apache 2.0. Aucun des deux n'est inclus : vous lancez le serveur vous-même.
