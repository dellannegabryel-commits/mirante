# Mirante

Suba no mirante. Mostra a tela. Assiste junto.

App desktop para compartilhar tela e câmera ao vivo entre amigos. Mesh P2P — o
vídeo vai direto de uma máquina para a outra, sem passar por servidor de mídia.

---

## Rodar

```bash
npm install
npm run signal     # terminal 1 — servidor de sinalização em :8787
npm run dev        # terminal 2 — o app
```

Abra duas instâncias, entre na mesma sala com nomes diferentes, e transmita.

### Build

```bash
npm run build       # typecheck + bundle
npm run dist        # instalador Windows (NSIS)
npm run dist:linux  # .deb + AppImage
npm run dist:mac    # .dmg + .zip, arm64 e x64 (sem assinatura, ver "Publicar")
```

---

## Arquitetura

```
┌───────────────────────────────────────────────────────────┐
│ Electron main                                             │
│   capture.ts        desktopCapturer + picker próprio      │
│   process-audio.ts  captura de áudio por aplicativo       │
│   hotkeys           funcionam com o jogo em foco          │
└──────────────────────────┬────────────────────────────────┘
                           │ contextBridge (preload)
┌──────────────────────────┴────────────────────────────────┐
│ Renderer (React)                                          │
│   mesh-session.ts   topologia — o "StreamBase" daqui      │
│   peer-link.ts      um RTCPeerConnection por espectador   │
│   sdp.ts            codecs, bitrate, Opus, contentHint    │
│   audio-mixer.ts    volume por pessoa + medidor de nível  │
└───────────────────────────────────────────────────────────┘
                           │ WebSocket (só sinalização)
┌──────────────────────────┴────────────────────────────────┐
│ server/  salas, descoberta de peers, credenciais TURN     │
│          mídia NUNCA passa por aqui                       │
└───────────────────────────────────────────────────────────┘
```

### Protocolo de sinalização

Cinco verbos:

| verbo | significado |
| --- | --- |
| `joinResponse` | admissão **e** oferta na mesma mensagem — economiza um RTT |
| `offer` / `answer` | SDP padrão |
| `iceCandidate` | trickle ICE |
| `reconnectOffer` | retoma depois de uma queda, sem derrubar a sessão |

---

## Decisões técnicas

| técnica | onde está |
| --- | --- |
| Um encoder só para N espectadores | `peer-link.ts` — a **mesma** `MediaStreamTrack` vai para todas as conexões. Nunca clonar: é o que deixa o Chromium compartilhar o encoder. CPU O(1) em vez de O(N). |
| `contentHint = 'detail'` + `maintain-resolution` | `sdp.ts` — texto continua nítido sob congestionamento, derruba fps em vez de resolução |
| Ordem de codec AV1 → VP9 → H.264 High | `sdp.ts` — AV1 ganha muito em conteúdo de tela |
| Opus `ptime:10`, estéreo, 320 kb/s, `useinbandfec=1`, `usedtx=0` | `sdp.ts` — frames de 10 ms cortam metade do atraso de empacotamento |
| Trickle ICE + `joinResponse` fundido | `peer-link.ts`, `protocol.ts` |
| `reconnectOffer` como verbo de primeira classe | `peer-link.ts#restartIce` |
| Telemetria via `getStats()` como ornamento | `signal-meter.tsx` — não é painel escondido, é a barra embaixo de cada pessoa |
| Abstração de topologia | `mesh-session.ts` — nada acima dela conhece `RTCPeerConnection`. Trocar por SFU mexe só nesse arquivo. |
| Fundo da câmera transparente pra transmissão | `camera-background.ts` — a sessão recebe um `MediaStream` comum. Ver seção abaixo. |

### O que fazemos melhor

1. **TURN de verdade.** Sem retransmissor, a escada de fallback para em
   candidato TCP host e quem está atrás de NAT simétrico simplesmente não
   conecta. O servidor emite credenciais efêmeras (ver abaixo).
2. **Áudio por aplicativo de verdade** — ver próxima seção.

### Limite honesto do mesh

Encodar uma vez resolve CPU, **não resolve upload**. Uma transmissão de 8 Mb/s
para 5 pessoas precisa de 40 Mb/s de subida, que nenhuma internet doméstica tem.
O servidor limita a sala a 8 pessoas (`MAX_PEERS_PER_ROOM`); na prática conte com
**4 espectadores** numa transmissão pesada. Acima disso o caminho é SFU, e a
abstração em `mesh-session.ts` existe para esse dia.

---

## Fundo da câmera

Uma imagem do seu PC atrás de você, no lugar do cômodo. Escolhida no seletor
de câmera, com prévia ao vivo — **Configurações → Fundo da câmera → Ajustar**.

- **Desligado é desligado.** Com "Nenhum" (o padrão) a webcam passa direto e o
  MediaPipe nem carrega.
- **Nada vem da rede.** O modelo (`assets/models/selfie_segmenter_landscape.tflite`)
  e o WASM do `@mediapipe/tasks-vision` vão dentro do app. São lidos por XHR
  porque `fetch` recusa `file://` dentro do `app.asar`.
- **A webcam nunca vai pra sessão.** `setCamera`/`swapDevice` param o que
  substituem; o `CameraFeed` guarda a webcam e publica um clone ou o canvas.
  Por isso ligar, desligar ou trocar o fundo ao vivo não reabre a câmera.
- **Nada sai antes do fundo estar pronto.** Publicar a câmera crua e trocar um
  segundo depois mostraria o cômodo que o fundo existe pra esconder.
- **Espelho só em você.** Na sua prévia a pessoa é invertida e a imagem não;
  o que os outros recebem nunca é espelhado.
- **O loop anda pelos quadros da câmera** (`MediaStreamTrackProcessor`), não
  por `requestAnimationFrame`, que para com a janela atrás do jogo.
- A imagem é reduzida pra no máximo 1280×720, JPEG 0.85, e guardada em
  `localStorage` na chave `mirante.customBackground`.

> **Limite honesto:** com a janela **minimizada** o Chromium rebaixa a
> prioridade do renderer e o fundo cai abaixo de 30 fps (medido entre 2 e 24).
> Coberta por outra janela — o jogo em tela cheia — fica em 23–29 fps.
>
> O MediaPipe tenta mandar telemetria pra `odml.pa.googleapis.com` e não tem
> opção pra desligar. O `connect-src` da CSP recusa; não libere `https:` ali.

---

## Áudio por aplicativo (o fim do eco)

Loopback de sistema captura tudo que sai da caixa de som — inclusive a voz dos
seus amigos voltando. É daí que vem o eco clássico de transmissão.

A solução é capturar **um processo só**. A voz nunca entra no buffer, então não
há o que filtrar.

`native/process-audio/` implementa isso com
`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK` (Windows 10 build 20348+):

```bash
npm --prefix native/process-audio install
npm --prefix native/process-audio run build   # precisa de Rust + MSVC
```

> **Não compilado ainda.** A máquina onde isto foi escrito não tinha toolchain
> Rust (`cargo: command not found`), então `native/process-audio/src/win.rs`
> nunca passou por um `cargo build`. Trate a primeira compilação como parte do
> bring-up. O app funciona sem o addon — o seletor some e sobra "sem áudio" ou
> áudio do sistema com aviso explícito de eco.

Apps que carregam voz (`discord.exe`, `ts3client_win64.exe`, `teams.exe`,
`zoom.exe`, o próprio `tvmirante.exe`…) são filtrados da lista em
`process-audio.ts#VOICE_APPS`, então nem dá pra escolher o eco por engano.

---

## Transferência de arquivo

P2P pela mesma conexão da sala: quem manda escolhe os arquivos, a sala tem
15 segundos pra aceitar e os bytes vão direto da máquina de um pro disco do
outro (Downloads, arquivo `.part` + rename, sha256 no final). O estado todo
vive no painel do dock — nenhum toast, nenhum som, nenhuma janela nova.

`npm run transfer-check` roda a lógica pura sem abrir o Electron.
Detalhe do protocolo em `docs/transferencia-p2p.md`.

---

## Servidor de sinalização

```bash
npm --prefix server install
PORT=8787 npm --prefix server run dev
```

Variáveis:

| variável | padrão | para quê |
| --- | --- | --- |
| `PORT` | `8787` | porta do WebSocket |
| `STUN_URLS` | `stun:stun.l.google.com:19302` | descoberta de IP público |
| `TURN_URLS` | — | retransmissor, ex. `turn:seu.host:3478` |
| `TURN_SECRET` | — | segredo compartilhado com o coturn |
| `TURN_TTL_SECONDS` | `43200` | validade da credencial |
| `MAX_PEERS_PER_ROOM` | `8` | teto da sala |

Sem `TURN_URLS` o servidor sobe em modo STUN-only e avisa no log. Funciona para
a maioria das redes domésticas e falha para NAT simétrico.

No coturn, use o esquema `use-auth-secret` com o mesmo `TURN_SECRET`:

```
use-auth-secret
static-auth-secret=<TURN_SECRET>
realm=seu.host
```

---

## Atalhos

Globais (funcionam com o jogo em foco):

| tecla | ação |
| --- | --- |
| `Ctrl+Shift+S` | transmitir / parar |
| `Ctrl+Shift+C` | câmera |
| `Ctrl+Shift+M` | microfone |

No Mac os mesmos três são `⌘⇧S`, `⌘⇧C`, `⌘⇧M`: os aceleradores são gravados como
`CommandOrControl` e o rótulo segue o sistema (`prettyShortcut` em
`src/renderer/src/components/shortcut-field.tsx`).

Na janela:

| tecla | ação |
| --- | --- |
| `F` | tela cheia |
| `T` | modo teatro |
| `Esc` | voltar ao normal |
| `M` | silenciar quem está no palco |
| `↑` `↓` | volume de quem está no palco |
| `←` `→` | trocar quem está no palco |
| `D` | telemetria (botão no palco) |

---

## Design

Mundo: um mirante à noite sobre a cidade. Céu azul-preto frio, luzes âmbar lá
embaixo, lâmpada vermelha de câmera no ar.

- Profundidade por **bordas e deslocamento de superfície**, zero sombra — em
  fundo escuro sombra não lê.
- Uma única cor de destaque (âmbar), usada em ~10% da tela.
- Âmbar significa "ação principal". Vermelho significa "no ar". Verde-fósforo
  significa "sinal bom". Nenhuma cor é decoração.
- `Archivo` na interface, `IBM Plex Mono` em todo número.

Tokens em `src/renderer/src/styles/tokens.css`.


---

## Publicar pros amigos (GitHub Releases + atualização automática)

### Uma vez só

1. **Suba o servidor de sinalização em algum lugar público.** Sem isso nada
   funciona fora da sua máquina — o app precisa de um endereço que todo mundo
   alcance. É um processo Node pequeno (`server/`), roda em qualquer VPS de
   5 dólares, Fly.io, Railway. Use `wss://` (TLS), porque `ws://` é bloqueado
   por muita rede.

2. **No GitHub:** Settings → Secrets and variables → Actions → Variables → nova
   variável `MIRANTE_SIGNAL_URL` com o endereço, ex. `wss://mirante.seudominio.com`.
   O `GITHUB_TOKEN` já existe sozinho, não precisa criar nada.

3. **Ajuste `repository.url` no `package.json`** pro seu repositório de verdade.

### A cada versão

```bash
npm version patch      # ou minor / major — cria o commit e a tag
git push --follow-tags
```

O workflow `.github/workflows/release.yml` compila no Windows, gera o ícone,
publica o instalador NSIS na Release **e** o `latest.yml` — que é o arquivo que
as cópias já instaladas consultam.

### Como a atualização chega neles

`electron-updater` consulta a Release na abertura e a cada 6 horas, baixa em
segundo plano e avisa. O indicador fica no dock, ao lado do Sair:

| estado | o que aparece |
| --- | --- |
| em dia | ponto apagado · clicável pra checar na hora |
| checando | ponto pulsando |
| baixando | barra fina com a porcentagem |
| pronto | botão lilás **Atualizar** com o número da versão |

**Nunca reinicia sozinho.** Fechar o app no meio de uma transmissão pra instalar
é a coisa mais grosseira que um app ao vivo pode fazer — o download acontece
antes de você ser perguntado, então aceitar é instantâneo, mas o momento é
escolha de quem está assistindo. Quem não clicar leva a atualização no próximo
fechamento normal.

### Duas ressalvas honestas

**O instalador não é assinado.** O SmartScreen vai mostrar "Windows protegeu seu
PC" na primeira instalação de cada amigo — eles precisam clicar em "Mais
informações" → "Executar assim mesmo". Resolver isso exige um certificado de
assinatura de código pago (algumas centenas de dólares por ano). As atualizações
seguintes são silenciosas; o aviso é só na primeira instalação manual.

**O Mac é build, não distribuição.** `npm run dist:mac` e o job `mac` do workflow produzem
`.dmg`/`.zip` para arm64 e x64, mas sem certificado da Apple (`$99/ano`, e não é o caso daqui) o
bundle é assinado só *ad hoc*. Nos macOS 15 e 26 isso significa: o controle-direito → Abrir que
existia antes **não existe mais**, e sobra System Settings → Privacidade e Segurança → **Abrir
assim mesmo** depois de uma tentativa bloqueada, com senha de admin — botão que só aparece cerca de
uma hora depois do bloqueio. Para quem tem terminal, o mesmo efeito é tirar o atributo de
quarentena do arquivo baixado:

```bash
xattr -d com.apple.quarantine ~/Downloads/Mirante-0.1.49-arm64.dmg
```

Por isso o Mac fica como build: quem quiser rodar, roda de um clone (`npm install && npm run dev`) ou
tira a quarentena do artefato do CI. **Arm64 para Apple Silicon, x64 para Mac Intel.**

**Sem atualização automática no Mac.** O auto-updater do Electron no macOS é o Squirrel.Mac, que se
recusa a trocar um app sem assinatura válida — o download aconteceria e a instalação falharia no fim.
`src/main/index.ts` nem liga o updater em darwin; no Mac a atualização é baixar o `.dmg` de novo pela
página de Releases (o link do dock leva a ela).

**O som compartilhado no Mac só vem do seletor do próprio macOS.** Não há API de loopback por
processo; o que existe é o CoreAudio Tap, e o Chromium só entrega isso quando o pedido de
`getDisplayMedia` é respondido pelo *picker nativo*, que é macOS 15+ (`useSystemPicker` no
`src/main/capture.ts`). No caminho de dentro do app a faixa de áudio chega **muda, sem erro e sem
prompt** — é o bug aberto [electron#52738](https://github.com/electron/electron/issues/52738), e por
isso a linha do gate de áudio não leva `darwin`. `restrictOwnAudio: true` no pedido tira o som que o
próprio Mirante está tocando, que é o eco que o addon do Windows existe para evitar.

**O que degrada no Mac** (mesmo caminho do Linux, com aviso na tela): áudio por aplicativo, a tecla
de falar apertando e segurando (precisa de gancho global de teclado — some da aba de Áudio), e o
"tal pessoa está jogando X" do lobby. O fundo da câmera, o mesh, a malha de codecs e a transferência
de arquivos não têm nada de Windows neles.

**Testado onde?** Nenhum Mac foi usado para escrever isto. O CI prova que o bundle compila, que os
dois archs saem, que a assinatura ad-hoc existe e que o `Info.plist` traz as quatro chaves de uso
(sem `NSMicrophoneUsageDescription`/`NSCameraUsageDescription` o sistema **termina** o app quando a
câmera abre; sem `NSAudioCaptureUsageDescription` a faixa de áudio morre muda). Permissão, captura,
loopback e Gatekeeper só uma pessoa com um Mac prova. As linhas de log que respondem isso estão em
`logPlatform()` (`src/main/index.ts`) e no `console.log` de faixas de `startSystemShare`
(`src/renderer/src/app.tsx`) — uma captura do arquivo de log (Configurações → caminho do log) resolve
a maioria das dúvidas. Lista do que conferir, nessa ordem:

1. o `.app` abre?
2. apareceram os prompts de Gravação de Tela e de Gravação de Sistema de Áudio?
3. a lista de janelas vem com nomes?
4. o vídeo chega do outro lado?
5. o áudio chega e o log diz `readyState: live` (e não `nenhuma`/`ended`)?
6. `⌘⇧S` global funciona com outra janela em foco?
7. copiar e colar no chat funciona (o menu do app existe)?
8. o overlay continua visível sobre uma tela cheia?
