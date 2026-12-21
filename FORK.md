# Este fork

Fork pessoal do [Handy](https://github.com/cjpais/Handy) com recursos extras.
Tudo o que é do fork mora em pastas próprias, para que puxar as atualizações
oficiais continue sendo um merge simples.

## Onde fica cada coisa

| Recurso                    | Arquivos do fork                                                       |
| -------------------------- | ---------------------------------------------------------------------- |
| Aba **Painel** (dashboard) | `src/fork/dashboard/`, `src/fork/i18n.ts`, `src-tauri/src/fork/`       |
| Exportar/importar dados    | `src-tauri/src/fork/backup.rs`, `src/fork/dashboard/DataTransfer.tsx`  |
| Instaladores do fork       | `.github/workflows/fork-release.yml`, `src-tauri/tauri.fork.conf.json` |

Linhas acrescentadas em arquivos do upstream (todas marcadas com `Fork`):

- `src-tauri/src/lib.rs`: `mod fork;`, `fork::dashboard::init(...)` e o comando
  `fork::dashboard::get_dashboard_events` na lista de comandos.
- `src/components/Sidebar.tsx`: dois imports e a entrada `dashboard`.
- `src/bindings.ts`: gerado automaticamente pelo `tauri dev`; inclui
  `getDashboardEvents` e o tipo `DashboardEvent`.

As traduções do fork ficam em `src/fork/i18n.ts` (inglês e português), fora
de `src/i18n/locales`, para não gerar conflito nos arquivos de tradução.

## Como o Painel conta

O histórico do Handy guarda só os últimos ditados (5 por padrão). Por isso o
Painel mantém um registro próprio em `dashboard.db`, ao lado do `history.db`,
alimentado pelos eventos do histórico: uma linha por transcrição com palavras,
caracteres, duração do áudio (lida do WAV), idioma e o começo do texto. Apagar
um item no Histórico apaga o texto do registro, mas mantém os números.

"Tempo economizado" compara com digitar a 40 palavras por minuto, menos o tempo
falando.

## Puxar atualizações do Handy oficial

```bash
git remote add upstream https://github.com/cjpais/Handy.git   # uma vez
git fetch upstream
git checkout main
git merge upstream/main
# Se houver conflito, quase sempre é em uma das linhas "Fork" acima.
# Em src/bindings.ts, aceite a versão do upstream e rode `bun run tauri dev`
# para regenerar o arquivo.
git push origin main
```

O GitHub também oferece o botão **Sync fork** na página do seu fork.

## Gerar instaladores

Em **Actions > Fork Release > Run workflow** (ou enviando commits para a
branch `fork-release`), o GitHub compila o app para macOS (chip Apple e Intel) e Windows e
publica os arquivos na página **Releases**.

- A versão é a do Handy oficial com o número da execução no patch
  (0.10.3, execução 7 = 0.10.3007), para cada build ser mais nova que a anterior.
- `src-tauri/tauri.fork.conf.json` é somado ao `tauri.conf.json` só nesse build:
  aponta o atualizador para as Releases deste repositório (assim o app nunca se
  "atualiza" para o Handy oficial e perde o Painel) e tira a assinatura do
  Windows, que usa credenciais do autor original.
- O app de Mac não é notarizado pela Apple: na primeira vez, clique com o botão
  direito no Handy > Abrir, ou libere em Ajustes do Sistema > Privacidade e
  Segurança.
- Atualização automática ainda está desligada (`createUpdaterArtifacts: false`).
  Para ligar: o repositório precisa ser público (o atualizador não baixa de
  repositório privado) e é preciso uma chave de assinatura do atualizador nos
  segredos do repositório (`TAURI_SIGNING_PRIVATE_KEY` e
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), com a chave pública no
  `tauri.fork.conf.json`.

O workflow "Main Branch Build" do upstream falha neste repositório porque
depende dos certificados do autor original; pode ser desativado em
Actions > Main Branch Build > Disable workflow.

## Levar o Handy para outro computador

1. Instale o Handy deste fork no outro computador (página **Releases**).
2. No computador atual: **Painel > Seus dados > Exportar dados…**. Isso cria
   uma pasta `Handy-dados-<data>` com histórico, gravações, registro do Painel e
   configurações (os modelos ficam de fora; o Handy baixa de novo).
3. Leve a pasta (AirDrop, pendrive, iCloud Drive) e, no outro computador, use
   **Painel > Seus dados > Importar dados…**. O Handy troca os dados e reinicia;
   o que havia antes fica em `backups-before-import/` dentro da pasta de dados
   do app (no Mac, `~/Library/Application Support/com.pais.handy`).

As permissões do macOS (Microfone e Acessibilidade) são por computador: o
Handy pede de novo na primeira vez.
