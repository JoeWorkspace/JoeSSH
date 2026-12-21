# JoeSSH QA Checklist

## Sync Service

- `GET /healthz` returns `200` and includes service name, version, and timestamp.
- `GET /readyz` returns `200` for process-local memory storage or writable JSON ledger storage, and returns `503` without exposing local filesystem paths if configured JSON ledger storage becomes unwritable after startup.
- Device registration accepts `desktop`, `web`, `ios`, and `android` platform values.
- Push rejects empty change sets with `400`.
- Push accepts non-empty change sets and returns an advanced cursor.
- Pull returns a stable `next_cursor` and no duplicate changes for the same cursor window.
- Idempotency is verified for repeated `changes[].id` submissions.
- Pull returns remote changes after `since` while excluding the requesting device's own changes.
- Stale-base pushes report entity conflicts instead of overwriting newer server changes.
- `GET /healthz` remains unauthenticated, while configured `ATLASTERM_SYNC_AUTH_TOKEN` gates all `/v1` sync traffic.
- Default sync CORS does not emit browser allow-origin headers; `ATLASTERM_SYNC_CORS_PERMISSIVE=1` is reserved for loopback local development and fails startup on non-loopback binds.
- Environment-provided sync/admin bearer tokens must be at least 32 characters, contain no whitespace/control characters, and be distinct.
- `ATLASTERM_SYNC_CORS_ORIGINS` accepts only HTTP(S) origins, restricts browser origins, and allows `Authorization`/`Content-Type` preflight headers before non-local deployment; it must not be combined with permissive CORS.
- `GET /v1/admin/snapshot` returns a Web Admin-compatible snapshot derived from the current sync ledger; it requires a dedicated `ATLASTERM_SYNC_ADMIN_TOKEN` distinct from the regular sync token, rejects the regular sync token with `403 admin_forbidden`, and fails closed with `403 admin_token_required` when the admin token is missing or reused.
- Sync registration and push requests reject fields that would make Web Admin snapshots malformed: `app_version` and optional `display_name` must be bounded, nonblank, trimmed, and free of control/Unicode format characters; `entity_type` and `entity_id` must be bounded canonical sync entity tokens before any change is accepted.
- `ATLASTERM_SYNC_RATE_LIMIT` configures per-client per-second request rate limiting (default: 100 req/s), rejects invalid values at startup, and accepts `0` only when an upstream proxy enforces rate limiting.
- `ATLASTERM_SYNC_STORAGE_PATH` enables the single-process JSON ledger, persisting `schema_version: 1`, registered devices, processed change IDs, accepted changes, and the latest cursor across service restarts.
- `ATLASTERM_SYNC_MAX_PUSH_CHANGES`, `ATLASTERM_SYNC_MAX_PULL_CHANGES`, `ATLASTERM_SYNC_MAX_STORED_CHANGES`, and `ATLASTERM_SYNC_MAX_LEDGER_BYTES` bound JSON ledger growth and pull page size; invalid or zero values fail startup, oversized existing ledgers fail startup before serving traffic, over-quota register/push requests return `413 ledger_quota_exceeded` while rolling back in-memory changes, and zero pull `limit` returns `400 invalid_sync_request`.
- JSON ledger `changes` remains complete sync history for paginated `pull since=0` and slow-device recovery; pull paging advances `next_cursor` over the scanned sequence window, does not skip filtered self changes, and requires clients to continue while `has_more` is true; `audit_log` is bounded operational history for recent Web Admin events and is compacted before persistence.
- Non-loopback Sync binds require sync bearer auth, metrics bearer auth, durable JSON ledger storage, and scoped CORS; `ATLASTERM_SYNC_ALLOW_EPHEMERAL_STORAGE=1` is only a short-lived evaluation escape hatch and must not be used for Public Beta self-hosted deployments.
- JSON ledger startup migrates legacy v0 ledgers that have no `schema_version`, and rejects future `schema_version` values before serving traffic.
- JSON ledger startup prepares the configured storage directory before serving traffic, acquires a `ledger.lock` single-writer guard, and fails fast if either step is not usable; `npm run qa:sync:config-guard-smoke` proves a non-loopback bind without metrics auth fails startup, proves a non-loopback bind without durable storage fails startup, proves a non-loopback bind with an unusable storage path fails startup, proves a non-loopback bind with permissive CORS fails startup, then proves a second service instance cannot use the same ledger while the first instance remains healthy, and docs explain stale-lock cleanup after host crashes.
- JSON ledger startup recovers from a valid `.bak` file when the primary ledger is missing or unreadable, and uses a complete `.tmp` file only when neither primary nor backup exists.
- Public Beta backup/restore smoke runs with `npm run qa:sync:backup-restore-smoke`, copying an operator ledger backup, corrupting the primary ledger, restoring through `.bak`, verifying pull/admin snapshot recovery, and checking backup recovery metrics with measured RPO/RTO. Packaged release evidence must come from the staged packaged lane below.
- Packaged Sync backup/restore release candidates must pass `npm run qa:sync:release-backup-restore-smoke`, binding the backup/restore drill evidence to the staged release binary path, that binary's sha256, and the checksum manifest.
- Register and push mutations return `503 storage_unavailable`, roll back in-memory changes, and ensure the same change ID can be retried if configured JSON ledger persistence fails; ledger quota rejections return `413 ledger_quota_exceeded` before acknowledging over-large pushes or over-capacity ledgers.
- A read-only ledger or a directory at the ledger, `.tmp` or `.bak` path makes `/readyz` return `503`. Removing the obstruction restores `200` without changing existing file contents.
- A poisoned shared ledger lock returns `503 sync_store_unavailable` for readiness, register, push, pull, admin snapshot and metrics requests that reach the lock. Liveness stays available. Request counters and rate limits survive recovery of their own locks.
- Sync container/runtime hardening keeps Docker builds locked to `Cargo.lock`, excludes generated and sensitive files through `.dockerignore`, documents read-only root filesystem operation, drops Linux capabilities, enables `no-new-privileges`, and sets memory, CPU, process, and tmpfs limits. The systemd example keeps `StateDirectory=joessh-sync`, `NoNewPrivileges`, `PrivateDevices`, strict filesystem protection, kernel/control-group protection, an empty `CapabilityBoundingSet`, address-family restrictions, and resource limits.
- Sync API route, status, auth, CORS, error-code, idempotency, and conflict documentation matches the shipped contract with `npm run qa:sync-api-docs`.
- Controller handoff hygiene is checked with `npm run qa:handoff-hygiene`, included in root `npm run qa`, and run by the CI lint job; it first runs isolated checker self-tests, then blocks duplicate active latest sections, missing prior continuation state headings, active separator gap regressions, stale session-resume directives, unsafe broad dispatch wording, active task-card compact uppercase two-digit numbering plus separator/padded/overlong/lowercase/trailing-suffix (ASCII, Unicode-letter, combining-mark/control-format, underscore, hyphen, dot, slash)/Unicode-lookalike ID regressions, historical-audit-line appended task-card regressions, safe dispatch queue order/scope/code-span/out-of-lane code-span and bare-path regressions including QA infra path code-span coverage, broad-scope alias regressions including Unicode-dash and control-format separators, exact English CORS-origin `allowlist` context/wording/policy-language regressions, disallowed legacy policy terminology including plural/hyphen/slash/dot variants and historical non-CORS-origin policy-term regressions throughout the handoff, active lane ledger ownership, Web admin active-lane, non-active lane/code-span, and stale-controller-context regressions, non-ledger active lane wording regressions, available lane ownerless wording regressions for exact `available - no active owner in this thread.` text, duplicate active coordination blocks, archived session reference labeling, active raw retired-thread UUID regressions, stale or qualified session prose regressions including closed/prior/obsolete restore/reopen/restart/revival, collision-note, and reverse lifecycle-status variants, retired archived-session ID regressions, valid UTF-8 hygiene inputs plus C0/C1 control-character, Unicode format-character, and active handoff mojibake regressions, stale Web Admin adminData/Web-only E2E/qa:web/root E2E/TerminalPane count regressions, `.git` metadata caveat regressions, duplicate or near-duplicate archived-session stop-warning regressions, exact `package.json` `test:handoff-hygiene` and `qa:handoff-hygiene` chaining, direct `node --test`, prose `node:test`, refactored/dynamic-template table-driven self-test counting, regex expected-failure default single-failure assertions, required `npm run qa:handoff-hygiene` live-scan count evidence plus loose handoff-count drift, production-source no-`aria-label` unit guard coverage, and protected-root blocklist terminology regressions in the live handoff.
- Handoff policy-term alias coverage treats `safelist`, `permitlist`, `permittedlist`, `permissionlist`, `acceptlist`, `admitlist`, `consentlist`, `consentedlist`, `validatedlist`, `verifiedlist`, `certifiedlist`, `approvedlist`, `approvelist`, `approvallist`, `greenlist`, `trustlist`, `trusted list`, `authorizedlist`, `grantlist`, `clearancelist`, `includelist`, `inclusionlist`, `accesslist`, `privilegelist`, `privilegedlist`, `eligiblelist`, `eligibilitylist`, `exceptionlist`, `exemptlist`, `exemptionlist`, and `bypasslist` variants as CORS-origin-only `allowlist` synonyms, so `safelists`, `SAFE_PATH_SAFELIST`, `permit:list`, `PERMITTED_PATH_PERMITTEDLIST`, `permission:list`, `acceptlists`, `ADMIT_PATH_ADMITLIST`, `CONSENT_PATH_CONSENTLIST`, `consented:list`, `VALIDATED_PATH_VALIDATEDLIST`, `verified:list`, `CERTIFIED_PATH_CERTIFIEDLIST`, `approved:list`, `APPROVE_PATH_APPROVELIST`, `approval:list`, `green-list`, `trust/list`, `trusted list`, `AUTHORIZED_PATH_AUTHORIZEDLIST`, `authorized:list`, `GRANT_PATH_GRANTLIST`, `granted:list`, `CLEARANCE_PATH_CLEARANCELIST`, `cleared:list`, `INCLUDE_PATH_INCLUDELIST`, `include:list`, `INCLUSION_PATH_INCLUSIONLIST`, `inclusion:list`, `ACCESS_PATH_ACCESSLIST`, `access:list`, `PRIVILEGE_PATH_PRIVILEGELIST`, `privileged:list`, `ELIGIBLE_PATH_ELIGIBLELIST`, `eligibility:list`, `EXCEPTION_PATH_EXCEPTIONLIST`, `except:list`, `EXEMPT_PATH_EXEMPTLIST`, `exemption:list`, `BYPASS_PATH_BYPASSLIST`, `bypass:list`, `CORS origin safelist`, `CORS origin permit-list`, `CORS origin permission-list`, `CORS origin consent-list`, `CORS origin verified-list`, `CORS origin greenlist`, `CORS origin trust-list`, `CORS origin approval-list`, `CORS origin authorized-list`, `CORS origin grant-list`, `CORS origin clearance-list`, `CORS origin inclusion-list`, `CORS origin access-list`, `CORS origin privilege-list`, `CORS origin eligibility-list`, `CORS origin exception-list`, `CORS origin exemption-list`, and `CORS origin bypass-list` cannot bypass the exact CORS-origin `allowlist` wording carve-out.
- Handoff blocklist terminology coverage rejects legacy `blacklist`, `banlist`, `barlist`, `bannedlist`, `denylist`, `disallowlist`, `exclude list`, `exclusion list`, `forbiddenlist`, `prohibitedlist`, `prohibitionlist`, `refusallist`, `rejectlist`, `revocationlist`, `suspensionlist`, `quarantinelist`, `restrictionlist`, separator, constant-style, and CJK variants such as `blacklists`, `black/list`, `BAN_PATH_BANLIST`, `ban:list`, `BARRED_PATH_BARREDLIST`, `bar:list`, `BANNED_PATH_BANNEDLIST`, `banned:list`, `DENY_PATH_DENYLIST`, `deny:list`, `DISALLOW_PATH_DISALLOWLIST`, `disallowed:list`, `exclusion-list`, `exclude/list`, `FORBIDDEN_PATH_FORBIDDENLIST`, `forbidden:list`, `PROHIBITION_PATH_PROHIBITIONLIST`, `prohibited:list`, `REFUSAL_PATH_REFUSALLIST`, `refused:list`, `REJECTION_PATH_REJECTIONLIST`, `reject:list`, `REVOCATION_PATH_REVOCATIONLIST`, `revoked:list`, `SUSPENSION_PATH_SUSPENSIONLIST`, `suspended:list`, `QUARANTINE_PATH_QUARANTINELIST`, `quarantined:list`, `RESTRICTION_PATH_RESTRICTIONLIST`, `restricted:list`, and Chinese black-list wording in active and historical handoff prose.
- Handoff broad-scope alias coverage also rejects cross-scope dispatch wording such as `code-wide`, `source-wide`, `file-wide`, `directory-spanning`, `path-spanning`, `test-suite-wide`, `spec-spanning`, `workstream-spanning`, `full code`, `full folders`, `across paths`, `cross-file`, `files-crossing`, `multiple lanes`, `several workstreams`, `many files`, `both services`, `various modules`, `numerous components`, `assorted paths`, `mixed packages`, `both of the services`, `several of the workstreams`, `various different modules`, `collection of services`, `group of paths`, `range of packages`, `a variety of modules`, `collection of the services`, `two lanes`, `1+ services`, `1 or more packages`, `one or more workstreams`, `at least two lanes`, `more than one package`, `over 3 modules`, `no fewer than two workstreams`, `3 services`, `2+ workstreams`, `two or more packages`, `couple modules`, `two of the lanes`, `pair of the lanes`, `pair of lanes`, `a couple of workstreams`, `two separate services`, `3 different packages`, `across code`, `throughout codebase`, `through packages`, `between services`, `among modules`, `touch packages`, `edit services`, `modify modules`, `handle packages`, `cover services`, `manage modules`, `own codebase`, `lead packages`, `coordinate services`, `orchestrate modules`, `supervise codebase`, `drive packages`, `direct services`, `steer modules`, `govern codebase`, `assign packages`, `delegate services`, `allocate modules`, `route codebase`, `responsible for packages`, `accountable for services`, `ownership of modules`, `coordination of codebase`, `responsibility for packages`, `accountability for services`, `oversight of modules`, `stewardship of codebase`, `assignment of packages`, `delegation of services`, `allocation of modules`, `routing of codebase`, `adjust services`, `revise codebase`, `work on packages`, `operate on modules`, `work in packages`, `operate over services`, `changes to packages`, `updates for services`, `edits in modules`, `modifications to codebase`, `package changes`, `service updates`, `module edits`, `codebase modifications`, `rewrite codebase`, `cross-code`, `code-crossing`, `any repository`, `entire repository`, `full repository`, `across repository`, `cross-repository`, `repository-crossing`, `across repositories`, `across apps`, `across test suites`, `all lanes`, `multi-workstream`, `lane-wide`, `cross-repo`, `multi-project`, `workspace-crossing`, `cross-package`, `multi-service`, `module-crossing`, and `cross-test-suite` inside safe dispatch lane scopes.
- Handoff product-surface broad-scope coverage also rejects product surface nouns in safe dispatch lane scopes, including `page-wide`, `view-spanning`, `full surfaces`, `several screens`, `various features`, `collection of pages`, `throughout routes`, `between views`, `endpoint pass`, `route sweep`, `screen changes`, `feature updates`, `any endpoint`, `all routes`, `every screen`, `cross-surface`, `multi-page`, and `views-crossing`.
- Handoff UI-surface broad-scope coverage also rejects interface surface nouns in safe dispatch lane scopes, including `dialog-wide`, `modal-spanning`, `full panels`, `several forms`, `various tables`, `collection of cards`, `throughout navigation`, `between dialogs`, `alert pass`, `menu sweep`, `toolbar changes`, `button updates`, `any modal`, `all tables`, `every form`, `cross-panel`, `multi-dialog`, and `controls-crossing`.
- Handoff data/config broad-scope coverage also rejects data, configuration, storage, and environment nouns in safe dispatch lane scopes, including `schema-wide`, `database-spanning`, `full settings`, `several environments`, `various caches`, `collection of records`, `throughout schemas`, `between datasets`, `config pass`, `schema sweep`, `cache updates`, `setting changes`, `any schema`, `all databases`, `every setting`, `cross-config`, `multi-dataset`, and `records-crossing`.
- Handoff content/resource broad-scope coverage also rejects documentation, asset, resource, media, style, and theme nouns in safe dispatch lane scopes, including `docs-wide`, `documentation-spanning`, `full assets`, `several resources`, `various artifacts`, `collection of images`, `throughout docs`, `between themes`, `guide pass`, `resource sweep`, `style updates`, `icon changes`, `any docs`, `all resources`, `every artifact`, `cross-asset`, `multi-theme`, and `images-crossing`.
- Handoff write-intent broad-scope coverage also rejects execution verbs before broad scope nouns, including `implement packages`, `build services`, `create modules`, `remove codebase`, `fix packages`, and `patch services`, inside safe dispatch lane scopes.
- Handoff release and maintenance broad-scope coverage also rejects verbs such as `deploy packages`, `develop services`, `deliver modules`, `ship codebase`, `improve packages`, `enhance services`, `maintain modules`, and `release codebase` inside safe dispatch lane scopes.
- Handoff hardening and optimization broad-scope coverage also rejects verbs such as `harden packages`, `secure services`, `optimize modules`, `upgrade codebase`, `modernize packages`, `repair services`, `stabilize modules`, and `polish codebase` inside safe dispatch lane scopes.
- Handoff hardening and optimization nominal broad-scope coverage also rejects noun phrases such as `hardening of packages`, `security fixes for services`, `optimization of modules`, `package upgrades`, and `service repairs` inside safe dispatch lane scopes.
- Handoff QA/review broad-scope coverage also rejects audit, review, inspection, validation, verification, and testing phrases such as `audit packages`, `review services`, `inspect modules`, `validate codebase`, `verify packages`, `test services`, `audits of modules`, and `package reviews` inside safe dispatch lane scopes.
- Handoff setup/migration broad-scope coverage also rejects cleanup, configuration, documentation, migration, integration, instrumentation, and wiring phrases such as `clean up packages`, `cleanup codebase`, `configure services`, `document modules`, `migrate codebase`, `integrate packages`, `instrument services`, `wire modules`, `documentation of services`, `package migrations`, and `service integrations` inside safe dispatch lane scopes.
- Handoff process-noun broad-scope coverage also rejects sweep, pass, round, and baseline wording before or after broad scope nouns, including `baseline packages`, `sweep services`, `package sweep`, `service pass`, `module round`, `codebase baseline`, `cleanup round for services`, `QA pass of modules`, and `maintenance sweep of workstreams`, inside safe dispatch lane scopes.
- Handoff write-intent noun broad-scope coverage also rejects nominal write phrases before or after broad scope nouns, including `implementation of packages`, `creation of services`, `removal of modules`, `patches to codebase`, `package implementations`, and `service fixes`, inside safe dispatch lane scopes.
- Safe dispatch scope parsing folds indented continuation lines into the owning lane before broad-scope checks, so continuation-only wording such as `across services` cannot bypass lane scope validation.
- Safe dispatch queue parsing rejects unexpected nonblank prose lines that are neither lane bullets nor indented lane continuations, preventing unscoped queue text from widening otherwise scoped dispatch lanes.
- Safe dispatch queue parsing also rejects nonblank gap text after the lane block and before the active lane ledger heading, so post-queue prose cannot widen dispatch ownership outside a lane entry.
- Active lane ledger parsing also rejects indented lane-like continuation bullets, broad active ownership scopes, non-active lane names/code spans inside the active detail, nonblank gap text after the ledger block before the stop warning, requires exactly one Web admin active lane and one current-workspace footer after the stop warning, and rejects unexpected footer text before the active separator, so post-ledger prose cannot imply owner or lane changes outside a ledger entry.
- Do-not-resurrect stop-warning parsing counts only the exact standalone warning line, so suffix text appended to the warning is treated as missing the stop warning plus unexpected ledger gap prose instead of passing through substring matching.
- Do-not-resurrect warning-shape coverage also rejects CJK stale-session resume wording such as Chinese "do not restore historical session" variants, so localized instructions cannot reopen archived sessions outside the exact stop-warning line.
- Active stale-session prose coverage also rejects CJK historical-session context wording, collision-note prose, and reverse lifecycle-status wording in the live handoff, so localized or indirect archived-session notes cannot appear above the separator outside the exact stop-warning path.
- Active stale-session lifecycle coverage also rejects continuation, adoption, following, inheritance, pickup, takeover, derivation, copy, delegation, handover, and transfer wording around historical session/thread/controller context, so active prose cannot implicitly continue retired work outside the exact stop-warning path.
- Root lint covers application packages, QA scripts, and Playwright specs (`apps/`, `packages/`, `scripts/`, and `tests/e2e/`) so release helpers and acceptance tests stay inside the ordinary QA path.
- Bundle-size QA keeps the 250KB startup-path budget enforced by `npm run qa:bundle-size`: the custom chunk checker still scans Web and Desktop build outputs, explicitly skips only the lazy desktop `xterm-*.js` vendor chunk as on-demand terminal code, and the `size-limit` aggregate desktop check excludes that same lazy chunk so the two gates share one budget model.
- Database-backed durable storage remains required before multi-writer or clustered production sync deployment.

## Mobile App

- App launches on iOS simulator, Android emulator, and Expo web.
- Expo Web launch and the no-endpoint offline fallback path are covered through
  static Expo Web exports served by the E2E mobile static web server at a 320 px
  Playwright viewport, including dark OS status-surface colors.
- The first screen fits 320 px wide screens without document-level horizontal overflow.
- Home screen component tests cover idle, registering, ready, offline fallback, structured-error, and dark-theme sync preview states.
- Sync preview transitions from ready to registering to presence checkpoint push to pulling preview state, including disabled busy action behavior.
- Native smoke uses locale-independent `testID` hooks for the no-endpoint
  offline fallback status, fallback error, preview command surface, and
  emergency recovery route rows.
- Expo Web E2E covers a mocked live register/presence-push/pull success path
  from the static mobile web server and verifies bearer authorization reaches
  every mobile sync request.
- Mobile reuses a server-assigned `device_id` for later registrations when the Expo install id is not UUID-shaped, while preserving UUID install id priority when available.
- Mobile retains the successful pull `next_cursor` for same-device refreshes; the next presence push uses it as `base_cursor`, and the next preview pull uses it as `since` without replacing that pull cursor with the push response cursor.
- Mobile treats stale `mobile_presence` checkpoint conflicts as non-blocking status-signal conflicts and still pulls the preview from the last successful cursor.
- Sync service calls use `POST /v1/devices/register`, `POST /v1/sync/push`, and `GET /v1/sync/pull`.
- Mobile persists explicit language choices and auto mode through native AsyncStorage, while invalid or unavailable storage falls back to automatic locale detection.
- Mobile service tests cover endpoint selection, optional bearer auth, server-assigned device id reuse, mobile presence checkpoint push, retained-cursor preview pulls, malformed successful register/push/pull responses, offline fallback, timeout, unauthorized, and emergency-channel preview behavior.
- Device status remains readable in light and dark OS themes, with component and Expo Web runtime coverage for the themed status surface.
- UI error handling preserves offline, timeout, unauthorized, and unknown sync error classifications.

## Desktop Workbench

- `npm run test:desktop-candidate-stage` runs the complete Store candidate
  contract suite and source-built MSIX tests, including source bindings,
  reviewed runtime test fingerprints and raw package/PE validation.
- Native document-start recovery runs before a stale cached frontend entry can
  prevent startup. It removes only JoeSSH's root `/sw.js` registration and known
  static caches on the native application origin, prevents native registration,
  bounds recovery/reload, and leaves connection storage and host-key trust intact.
  Real browser regression coverage must begin with an active legacy worker and
  an unavailable old entry, verify recovery and preserved state, and retain PWA
  offline behavior. The installed Store upgrade pilot must separately verify a
  saved synthetic profile after a cold launch; see the
  [native acceptance requirements](windows-store-native-verification.md#startup-cache-upgrade-acceptance).
- Closing the Connect dialog by its close button, Escape, backdrop, or owner
  unmount invalidates any pending host-key probe; a late probe result must never
  start authentication. Explicit invalid ports such as `0` and `99999` remain
  visible and fail validation instead of silently falling back to port 22.
- In the Store build, opening Connect from the getting-started guide while a
  built-in sample is selected opens a blank New connection form. Creating the
  profile continues to Connect with its host, port, and username; existing
  custom and Quick Connect profiles keep their targets, including an explicitly
  entered Quick Connect address that happens to match a built-in sample. The
  Store runtime tests cover these paths with an IPC mock and assert that no host-key probe or
  authentication happens before the user supplies credentials. This is browser
  behavior evidence, separate from real SSH and installed Store verification.
- Terminal panes render with LTR terminal content under LTR and RTL UI locales.
- The status bar reports the selected profile's SSH connection state using
  localized online/disconnected copy. It must not show a fixed session count
  or imply that selecting a disconnected profile closes other live sessions.
- Terminal session rendering uses structured line IDs so repeated command text does not collide or reorder in React.
- Terminal command input accepts safe commands through the local safety preflight before they reach the session log.
- One-shot `ssh_exec` command output is capped at 1 MiB in the core SSH read loop, and Tauri maps output-limit failures to a stable renderer-safe error instead of buffering unbounded stdout.
- Dangerous transcript commands such as `sudo rm -rf /` are blocked with an
  accessible policy alert and are not appended to the session log. The native
  Tauri `ssh_exec` IPC boundary runs the core command-safety blocklist before
  opening the session. Interactive `pty_write` uses a bounded, best-effort
  preflight for explicit input, including common cursor edits, deletion,
  bracketed paste, and chunk boundaries. Remote history, completion, shell
  expansion, aliases, and full-screen programs are not reconstructable from
  input bytes alone; this preflight is an accident-prevention aid, not remote
  authorization or a guarantee of the command the shell executes. Native
  `PTY_COMMAND_BLOCKED` rejections are surfaced in the xterm status bar as an
  assertive alert and the PTY remains open for the next safe command. Per-session
  serialization, input limits, I/O timeouts, output acknowledgement, and
  cancellation remain enforced by the PTY runtime.
- Command palette, SFTP, settings, team access, shared vault, and audit context flows remain keyboard and screen-reader reachable.
- Automated Axe checks tagged for WCAG 2.2 AA run with the normally disabled `target-size` rule enabled; focusable controls retain at least a 24 CSS pixel target or equivalent spacing, and focused controls scroll fully into view without being obscured by a scroll-container edge.
- `npm run qa:accessibility-readiness` validates the public assessment-in-progress notice, explicit no-formal-conformance-claim boundary, known limitations, safe accessibility feedback form, WCAG 2.2 E2E wiring, and focus scroll-padding contracts before release.
- SFTP upload/download uses a 25 MiB per-operation safety limit; the UI refuses known oversized remote downloads and local uploads before allocating file bytes where possible, remote listing entry names must pass safe single-segment validation before navigation/download/upload path joins, the core SFTP downloader enforces the cap before and during remote reads, and the Tauri backend rejects oversized upload IPC payloads before writing.
- SFTP allows only one transfer at a time per transfer hook, including repeated
  clicks before the next render. Upload requires a ready directory listing for
  overwrite confirmation; file selection keeps its originating session and
  directory even when the visible tab changes. Replacing the directory backend
  lists its initial path, never the previous backend's navigated path. A stale
  transfer completion cannot release a replacement backend's transfer lock.
- Team access review flow opens from the Review action, supports keyboard approval/rejection, updates pending JIT state, and records an audit event.
- Connection Move to group actions persist validated per-connection group overrides and survive reload without mutating the base connection catalog.
- Connection drag ordering persists validated per-connection order and survives reload without dropping newly added default connections.
- Terminal command history supports repeated ArrowUp/ArrowDown traversal through prior accepted commands.
- Transcript/preview terminal panes remain scrollable through virtualized logs
  when inactive, preserve their reading position on mount and log updates, and
  opening search observes the existing log container. Automatic output following
  applies only to active panes. Editing
  input after repeatedly reaching the oldest history entry exits history
  navigation, so ArrowDown cannot overwrite the edited draft. Native interactive
  SSH uses the separate Xterm surface.
- Native PTY output retains an explicit exit status received after SSH EOF.
  Transport loss, signal termination, and closure without an exit status emit
  `Failed`, never an invented successful exit. After EOF the reader waits at most
  five seconds for completion; normally idle shells without EOF have no such
  deadline. Loopback russh tests cover protocol ordering and the timeout, separate
  from real OpenSSH and installed Store acceptance.
- Desktop real SSH dogfood runs in CI with `npm run qa:desktop:real-ssh-smoke`
  against a loopback OpenSSH fixture with `JOESSH_REAL_SSH_SMOKE=1`, covering
  host-key probe and pinned trust, password authentication, exec, PTY output,
  SFTP list/download/upload/overwrite, local `direct-tcpip` forwarding, and
  forward shutdown through the same Rust core used by the Tauri shell.

## Web Admin

- Web Admin production-source Contacts Picker guard blocks `ContactsManager`, direct/optional/bracket contact-book access, computed string-key contact access, destructured `navigator` contact access, and type-cast contact access.
- Web Admin production-source protocol handler guard blocks `navigator.registerProtocolHandler` and `navigator.unregisterProtocolHandler` entrypoints, including optional-chained, bracket/computed string-key, destructured, and type-cast access.
- Web Admin production-source browser app-integration guard blocks Presentation API, Web Locks, Idle Detection, App Badging, installed-related-apps, launch queue, window-controls overlay, and directory-picker entrypoints, including bracket/computed string-key, destructured, and type-cast access; manifest integration keys such as `display_override`, handlers, related apps, scope extensions, and URL/share targets are guarded even when escaped or nested inside static manifest objects.
- Web Admin production-source fingerprinting/environment-probe guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to `navigator` identity/capability fields, `performance.memory`, `screen` color-depth fields, and `visualViewport`.
- Web Admin production-source media/canvas capture and local-recognition guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to media capture, canvas capture/export, MIDI, canvas/audio contexts, and local-recognition constructors so hidden capture aliases fail source review.
- Web Admin production-source DOM expansion and credential guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to shadow DOM, editable content, DOM parsing/serialization, document command/range entrypoints, custom elements, popovers, and browser credential APIs so hidden DOM expansion aliases fail source review.
- Web Admin production-source native browser dialog guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to `alert`, `confirm`, `prompt`, `print`, `beforeunload`, and `onbeforeunload` so hidden blocking-dialog or leave-interception aliases fail source review.
- Web Admin production-source observer/frame scheduler guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to animation/idle frame callbacks, microtask scheduling, observers, and scheduler task/yield entrypoints so hidden scheduling aliases fail source review.
- Web Admin production-source device sensor and immersive hardware guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to sensor constructors, gamepad/vibration/XR navigator entrypoints, and screen-orientation locks so hidden hardware aliases fail source review.
- Web Admin static shell source guard extends source review to a pinned static source inventory of generated-entry, fallback, metadata, text, Service Worker, SVG, and extensionless deployment header assets for exact fallback document titles, baseline fallback document shell metadata (`doctype`, `lang`, `charset`, viewport, theme color, color scheme, and referrer), exact `index.html` app-shell document metadata for the Vite entry document (`doctype`, `lang`, shell boundaries, charset, viewport, description, app/mobile, CSP, Permissions-Policy, referrer, `nosniff`, Open Graph, Twitter, and title), exact `manifest.json` install metadata for the JoeSSH Admin launcher, shortcut, category, icon, color, scope, orientation, standalone-display baseline, and duplicate-key-free JSON source hygiene, exact `favicon.svg` asset baseline for the 32px rounded dark tile plus blue/white JoeSSH mark, exact `_headers` deployment HTTP header asset baseline for frame-ancestor denial, clickjacking fallback, `nosniff`, referrer policy, and disabled browser capability directives, exact `robots.txt` root crawl directive, `humans.txt` team/site metadata, and `.well-known/security.txt` security-contact metadata baselines, static `sw.js` Service Worker event, precache, navigation fallback, and trim-policy baseline, static shell text encoding hygiene that rejects C0/C1 controls, Unicode format characters, replacement characters, and common mojibake fingerprints, static shell text format hygiene that rejects CR/CRLF line endings, missing or duplicate terminal newlines, and trailing whitespace, per-asset static shell byte budgets for all audited source carriers, fallback security meta tags for CSP, `nosniff`, and Permissions-Policy, exactly one native fallback `<main>` landmark per fallback page, centered full-viewport fallback page frames with stable typography, full-width cards capped at 400px with long-token wrapping, and readable muted descriptions, decorative fallback icons hidden with `aria-hidden="true"` while preserving their 3rem scale and 1rem spacing, visible fallback heading and description text, the 404 status-code marker plus muted uppercase visual styling, root `href="/"` recovery action links, primary action visual affordance styling with style-block count confined to the single audited fallback style block per fallback page, exact action source/selector wiring across base, hover, focus, reduced-motion, and forced-colors rules, no unused fallback `button` selectors or markup, 44px minimum touch targets, and long-label wrapping, visible focus outlines, reduced-motion transition removal, forced-colors action borders, no fallback source-level `role` attributes, source-level `aria-label` attributes, redundant `role="main"` landmarks, `autofocus` or `tabindex` focus overrides, static `contenteditable`, `draggable`, or `popover` interaction attributes, exact Vite app root mount coverage requiring only `index.html` to contain one `<div id="root"></div>`, raw HTML injection helpers, dynamic script execution helpers, script elements outside the exact Vite module entrypoint, exact static `<link>` permitted-set coverage for the Vite favicon and manifest links, inline `on*=` event-handler attributes, inline `style=` attributes, meta refresh redirects, base elements, unsafe URL protocols, realtime communication, navigation mutation, cross-window messaging, form submission, passive resource loading, clipboard/file transfer, privileged APIs, Contacts Picker, protocol handlers, app integration, fingerprinting probes, device sensors, media/canvas capture, DOM expansion, native dialogs, and observer/frame scheduling; non-Service Worker shell pages, metadata, and `_headers` also block browser storage, network, and timer entrypoints while keeping Service Worker fetch/cache/timer/storage behavior under its dedicated audited contracts.
- Web Admin production-source browser-storage guard permits only the audited language preference `window.localStorage.setItem` and `window.localStorage.getItem` callsites in `localization.ts`, counts exact storage callsites, and blocks direct, optional, bracket/computed string-key, destructured, and type-cast local/session storage, IndexedDB, cookie, Cache API, or storage-manager entrypoints so hidden storage aliases fail source review.
- Web Admin production-source browser-network guard permits only the audited `loadAdminDashboard(window.fetch.bind(window), ...)` shell entrypoint in `main.tsx`, counts exact browser network callsites, and blocks direct, optional, bracket/computed string-key, destructured, and type-cast fetch, worker, socket, event stream, broadcast channel, XHR, or beacon entrypoints so hidden network aliases fail source review.
- Web Admin production-source navigation-mutation guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to `history.pushState`/`replaceState`, `location.assign`/`replace`/`href`, and `window.open`, plus `_blank`/opener markup, so hidden navigation aliases fail source review while hash-aware in-app navigation remains audited.
- Web Admin production-source cross-window messaging guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to `postMessage`, `MessageChannel`/`MessagePort`, `document.domain`, and window relationship surfaces such as `frames`, `name`, `opener`, `parent`, and `top`, so hidden frame/opener aliases fail source review.
- Web Admin production-source form-submission guard blocks form markup, submit event listeners, direct, optional, bracket/computed string-key, destructured, and type-cast `submit`/`requestSubmit` calls so hidden form-post aliases cannot bypass the centralized live snapshot loader.
- Web Admin production-source passive-resource guard blocks passive media/frame/resource markup, preload/prefetch/srcset/poster attributes, `Image` constructors, and direct, optional, bracket/computed string-key, destructured, or aliased `document.createElement(...)` calls for media/frame/resource tags so hidden passive loads cannot bypass the audited snapshot path.
- Web Admin production-source service-worker registration guard keeps Service Worker API entrypoints centralized in `sw-register.ts`, including direct, optional, bracket/computed string-key, destructured, and type-cast service-worker access, and counts the exact audited `sw-register.ts` probe, container, registration, controller, and controller-change callsites so production UI modules cannot add separate background registration, readiness, or lookup paths.
- Web Admin production-source browser timer guard permits only the audited admin snapshot request timeout, matching `clearTimeout`, and service-worker hourly update scheduler callsites, and counts exact callsites so extra timers in those files fail source review.
- Web Admin production-source clipboard/file-transfer/Web Share guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to clipboard, native share, object-URL, drag/drop, download, and file-picker entrypoints.
- Web Admin production-source privileged browser API guard blocks direct, optional, bracket/computed string-key, destructured, and type-cast access to fullscreen, geolocation, media devices, permissions, notifications, payments, Bluetooth/HID/Serial/USB, wake locks, and save-file picker entrypoints.
- Dashboard renders at desktop and mobile viewport sizes.
- Dashboard metric cards expose a named list/listitem structure with accessible names that include both the metric label and formatted value.
- Web Admin member and managed-device ARIA tables expose heading-derived accessible names, row and column counts, row/column indexes, and data-row `rowheader` cells for consistent assistive-technology table navigation, and mobile table headers stay in the accessibility tree while visually collapsed.
- Web Admin member and managed-device data rows expose accessible names via `aria-labelledby` references to their visible cell values instead of constructed row `aria-label` strings for row-level screen-reader navigation.
- Role-permission list items expose accessible names composed from the visible role name, scope, member count, and risk badge.
- Audit-event list items expose accessible names composed from the visible time, actor, action, and target.
- Navigation landmark, navigation links, the unique main content landmark, refresh control, and the language selector have accessible names; Web Admin navigation landmark derives its name from a hidden heading, navigation links derive their names from visible link text without redundant `aria-label` overrides, the populated Web Admin shell renders without any `aria-label` attributes, the refresh icon button derives its stable name from hidden button text while loading progress remains an `aria-describedby` description, the language selector derives its name from the visible label via `aria-labelledby` while describing the currently resolved language, the active navigation item updates hash-aware `aria-current="location"` on direct hash loads and link clicks, the Storage navigation target exposes a heading-derived Storage/managed-devices table name, nav links avoid stale target-control metadata that can trip axe regressions, and the sidebar wrapper does not add a redundant complementary landmark.
- Web Admin E2E runs axe on the fixture dashboard plus `401` and `403` authentication-required, empty, and unavailable live snapshot states in desktop and mobile projects, blocking critical or serious WCAG 2/2.1 A/AA violations.
- Dashboard data renders through the admin snapshot boundary, with live loading by default and fixture fallback only through explicit `?adminSnapshot=fixture`.
- Live Web Admin defaults to the same-origin `/api/admin/snapshot` proxy, with bearer authorization injected server-side only; `VITE_ATLASTERM_ADMIN_SNAPSHOT_URL` is limited to non-secret snapshot URL overrides, while unsupported URL protocols, protocol-relative snapshot URLs, non-root-relative snapshot URLs, malformed absolute snapshot URLs including HTTP(S) scheme-without-authority forms, raw whitespace- or backslash-bearing configured URLs, configured URLs with embedded userinfo credentials, and C0/C1 control- or Unicode format-character-bearing configured URLs fall back to the same-origin default at the loader boundary; URL fragments are stripped before live snapshot requests.
- Live Web Admin trims the configured snapshot URL and falls back to `/api/admin/snapshot` when it is unset or blank.
- Live Web Admin E2E covers a Sync API-compatible `/v1/admin/snapshot` endpoint behind the same-origin `/api/admin/snapshot` proxy, with bearer authorization attached server-side and omitted from browser requests.
- Real Web Admin + Sync E2E runs with `npm run qa:e2e:web-real-sync:fresh`, starts the Rust Sync Service with temporary JSON ledger storage, seeds devices and a sync change through real `/v1` APIs, then verifies the browser renders the real `/v1/admin/snapshot` projection through the same-origin `/api/admin/snapshot` proxy without page-side bearer auth.
- Public Web Admin proxy smoke covers
  `deploy/web-admin/node-admin-snapshot-proxy.mjs`, verifying startup token
  validation, configurable admin snapshot response byte limits, oversized
  upstream snapshot rejection, same-origin `/api/admin/snapshot` routing,
  server-side bearer injection, browser Authorization replacement, non-loopback
  `ATLASTERM_WEB_ADMIN_PROXY_BIND` rejection unless
  `ATLASTERM_WEB_ADMIN_PROXY_ALLOW_PUBLIC_BIND=1` is explicitly set behind an
  authenticating reverse proxy, and closed-by-default route handling with
  `npm run qa:web-admin-proxy-smoke`.
- Web Admin + self-hosted Sync release topology smoke runs with
  `npm run qa:web-admin-sync-topology-release-smoke`, serves release-like Web
  Admin `dist`, packages and verifies the staged Sync release binary, routes
  same-origin `/api/admin/snapshot` through the production Node proxy into that
  local Sync Service, and verifies Sync readiness, admin auth, scoped CORS,
  empty snapshot projection, populated snapshot projection after real
  register/push API writes, browser Authorization replacement, and the bad
  upstream admin-token error path.
- Web Admin bundle token scanning runs with
  `npm run qa:web-admin-bundle-token-scan`, rebuilds Web Admin, and rejects
  legacy admin snapshot auth env names, JoeSSH token environment variable names,
  bearer token literals, sentinel token values, and high-entropy credential
  literals in `dist`.
- Live Web Admin admin snapshot loading times out boundedly when either the request itself or the JSON response body stalls, rather than leaving the console in an indefinite loading state.
- Live Web Admin admin snapshot loading caps response bodies at 1 MiB before JSON parsing, using `Content-Length` and streaming byte counts when available, and reports oversized snapshots with safe localized error copy instead of retaining raw payload text.
- Live Web Admin aborts stale in-flight refresh requests and body reads before rendering newer live snapshot data, while the refresh control exposes a busy state and hidden loading description.
- Web Admin remains usable when browser language storage is unavailable, rejects padded/control/format-character URL or stored language choices back to safe fallback resolution, and keeps in-memory language changes applying when storage writes are blocked; production-source unit coverage keeps browser storage access centralized in the localization module so the shell cannot bypass the guarded storage helpers.
- Web Admin skip link moves focus to the named main content landmark, and hidden stable fallback strings do not leak English names into localized accessibility trees.
- Live Web Admin preserves malformed dynamic device `lastSeen` and audit `time` strings as visible raw values instead of allowing JavaScript date parsing or formatter errors to crash the dashboard, and omits invalid audit `datetime` attributes for malformed machine-readable times.
- Live Web Admin rejects malformed numeric snapshot counters, including negative or fractional metrics, member device counts, and role member counts, before rendering trusted dashboard totals.
- Live Web Admin rejects blank IDs, leading/trailing-whitespace IDs, duplicate trim-equivalent IDs, and non-canonical ID tokens outside lowercase ASCII letters, digits, `.`, `_`, `:`, and `-` within snapshot lists before React can render ambiguous keyed rows for audit events, devices, members, or roles.
- Live Web Admin rejects blank, padded, C0/C1 control-character, or Unicode format-character required display fields before rendering trusted device, member, role, or audit table data.
- Device table remains readable with long device names and cursor values; Web Admin E2E injects long live snapshot values and checks for no document-level horizontal overflow on desktop and mobile projects.
- Team members and device tables expose custom table row/column counts, indexes, and row headers, and keep field context in mobile single-column layouts with rendered cell labels after headers collapse, including English LTR and Arabic RTL paths.
- Team members table shows name, email, role, invitation state, and registered device count.
- The team overview region exposes a stable heading-derived region name for screen-reader navigation; team metrics, team members, role permissions, managed devices, and recent audit events expose list/table names from hidden headings instead of anonymous `aria-label` strings; team members, role permissions, device status, and audit-log panels expose named region landmarks from their visible headings, with panel descriptions tied to their visible source or scope summaries.
- Role permissions panel distinguishes admin, operator, and viewer access levels and exposes the role cards as a named list.
- Audit log shows actor, action, target, and timestamp for membership, sync, and policy events, with recent fixture and live events exposed as a named list/listitem set whose item names include the event fields.
- Device status view includes owner, platform, cursor, health state, and last-seen signal.
- Empty, loading, authentication-required, unavailable, and populated states are covered before service integration, including both `401` and `403 admin_forbidden` live snapshot responses; both authentication-required paths plus empty and loading panels keep `status`/`polite` live-region semantics while unavailable/error panels use `alert`/`assertive` semantics, non-ready panels compose their accessible names from the visible badge plus title, unavailable/error panels show safe localized recovery copy while redacting raw admin snapshot error details from network, JSON, non-JSON media-type, HTTP, and malformed shape failures, the configured admin snapshot bearer token is kept out of state-panel and page text even when mocked failure payloads contain it, the render state does not retain raw `AdminDataError.message` strings, and visible message copy remains associated through `aria-describedby`.
- Fatal Web errors render through the localized Web error boundary with named/described `alert`/`assertive`/atomic semantics, safe localized recovery descriptions instead of raw exception messages, localized reload actions across English and Simplified Chinese E2E paths, runtime language-switch fallback coverage, and unit coverage for reload action dispatch.
- Localized non-ready states preserve the same live-region, message-description, and focus semantics outside English, including the Simplified Chinese empty snapshot path.
- Admin console does not expose sync data without authentication.

## Internationalization

- Desktop and Web default to Simplified Chinese (`zh-CN`) when no persisted language preference exists.
- Desktop and Web select language from OS/browser region before sign-in and keep that choice after sign-in.
- Explicit user language choice overrides automatic region detection across desktop, web, and future mobile surfaces.
- English (`en-US`) is fully usable for global buyers, including navigation, command palette, team mode, SFTP, settings, billing, audit, and error states.
- Traditional Chinese (`zh-TW`), Japanese, Korean, German, French, Spanish, Portuguese (Brazil), Hindi, and Arabic at minimum render without broken layout or clipped controls.
- RTL readiness is checked for Arabic: navigation order, table alignment, icon spacing, and terminal content remain usable even if terminal text stays LTR.
- Strict i18n E2E checks verify `zh-CN`, `en-US`, and `ar-SA` core flows, including localized accessible names and Arabic `dir=rtl`.
- Locale-specific date, time, number, file size, latency, and relative-time formatting are verified for Chinese, English, Japanese, German, French, Spanish, Portuguese, Hindi, and Arabic.
- Search, command palette, connection library, SFTP filenames, audit actor names, and team member names support Chinese, accented Latin, Korean, Japanese, Hindi, Arabic, and Emoji input.
- Fallback behavior is deterministic: missing translations fall back to English for developer builds and are blocked from production release.
- Release translation completeness is checked with `npm run qa:i18n-release`, which reports missing keys per advertised locale before production builds.
- Every advertised locale has full translation-key coverage in unit tests, and `npm run qa:i18n-release` blocks any future fallback-dependent release pack.
- Locale QA rejects known mojibake fingerprints and literal `?` replacement marks in shipped translation strings when the English source is not itself a question.
- Scripted visual QA covers Web Admin desktop/mobile, including the collapsed mobile table field-label layout, desktop workbench wide/narrow, and mobile companion web widths for Chinese default and English region paths with `npm run qa:e2e:visual`; `npm run qa:e2e:visual:fresh` verifies the same baselines on fresh local ports.

## E2E

- Playwright smoke tests pass for desktop Chromium, mobile Chrome, and static
  Expo Web mobile companion profiles.
- E2E setup starts the web app without depending on global tooling.
- Web admin E2E verifies fixture fallback, live snapshot loading, refresh-control hidden-text naming and busy/loading descriptions, stale live refresh and body-read abort handling, team dashboard, navigation landmark hidden-heading naming without a redundant complementary landmark, rendered populated-shell no-`aria-label` contract, visible-text navigation link names without redundant `aria-label` overrides, language-selector visible-label naming plus current-language descriptions, hash-aware `aria-current="location"` state, Storage navigation target naming, unique main content landmark naming, dashboard overview heading-derived region naming, dashboard list/table hidden-heading naming, dashboard panel region naming, members data-source descriptions, roles access-model descriptions, device and audit panel scope descriptions, metric list/listitem semantics and accessible names, role-permission list semantics and item names, fixture and live audit-event list semantics and item names, member/device table row-column metadata, row headers, and row names from visible-cell `aria-labelledby` references, managed device status, production-source no-`aria-label` unit guard, raw-error-detail unit guard, raw HTML-injection unit guard, unsafe URL protocol unit guard, dynamic script execution unit guard, browser-storage centralization unit guard, browser-network centralization unit guard, realtime browser communication source guard, browser timer source guard, observer/frame scheduler source guard, navigation-mutation unit guard, cross-window messaging source guard, form-submission source guard, passive-resource source guard, clipboard/file-transfer/Web Share API source guard, privileged browser API source guard, Contacts Picker source guard, browser app-integration source guard, service-worker registration source guard including once-only load registration, device sensor and immersive hardware source guard, browser fingerprinting/environment-probe source guard, media/canvas capture and local-recognition source guard, DOM expansion and credential source guard, native browser dialog source guard, lazy locale chunk fallback unit guard, service-worker update failure unit guard, CSP/Permissions-Policy missing-meta injection plus attribute-order/attribute-name-boundary/quote-resilient rewrite unit guard, CSP connect-src admin snapshot origin boundary unit guard including C0/C1 control and Unicode format-character URL rejection, and built HTML security-header meta directive parsing for `connect-src`, `base-uri`, `form-action`, `object-src`, and `upgrade-insecure-requests` across app and static fallback pages, including duplicate directive, wildcard `connect-src`, and HTTP-only `frame-ancestors`-in-meta regressions; static deployment `_headers` must provide CSP `frame-ancestors 'none'`, `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, Referrer-Policy, and Permissions-Policy lines so clickjacking protection and core browser headers are real HTTP headers, non-populated snapshot states with composed badge/title accessible names, localized non-ready status semantics and message descriptions, 401/403 authentication status semantics, error-state alert/assertive semantics with raw admin snapshot detail and bearer-token redaction, Web error-boundary alert semantics including runtime language switches and raw-exception redaction, axe accessibility coverage across populated and non-ready states, skip-link focus transfer, blocked-storage language resilience, hidden stable fallback a11y hygiene, and mobile localized table labels.
- Static deployment `_headers` are verified by `npm run qa:security-headers` in both Web and Desktop build outputs, including HTTP clickjacking protection and core browser header lines that HTML meta tags cannot enforce.
- Web admin live snapshot requests use an explicit read-only `method: "GET"` with `body: null`, send no browser-side bearer authorization, opt out of browser/HTTP cache storage with `cache: "no-store"`, avoid page-lifecycle queueing with `keepalive: false`, restrict ambient cookies to same-origin requests with `credentials: "same-origin"`, require normal CORS response checks with `mode: "cors"`, suppress page-referrer disclosure with `referrerPolicy: "no-referrer"`, reject redirected snapshot responses with `redirect: "error"`, require a JSON response media type before parsing the body, classify `401`/`403`/`5xx` responses before reading raw bodies, bound snapshot body bytes before JSON parsing, normalize fetch/JSON/oversize failures to safe `AdminDataError` messages, reject blank/padded/C0/C1 control- or Unicode format-character record IDs, non-canonical record-ID tokens, and blank/padded/C0/C1 control- or Unicode format-character display fields before render code can consume them, and avoid leaking sync data when the endpoint returns `401` or `403`; production-source unit coverage keeps browser network entrypoints centralized through the tested admin snapshot loader so UI code cannot bypass the guarded proxy, abort, timeout, validation, body-size, and safe-error pipeline.
- Web admin live snapshot recovery verifies the refresh control can move from an authentication-required state back to populated live data, then clear previously rendered live tables and audit events if a later refresh returns `403 admin_forbidden`, while preserving authentication status/polite semantics and focus handoff across both transitions.
- Desktop E2E covers the Team Access review action, keyboard approval, summary update, and audit trail feedback.
- Desktop E2E covers connection context-menu actions and verifies Move to group persists across reload.
- Desktop E2E verifies connection drag order, keyboard connection reorder persistence, and terminal command history traversal.
- Desktop accessibility E2E verifies the workbench, light theme, command palette, SFTP panel, settings panel, and team access panel have no critical or serious axe violations; the desktop accessibility E2E project is runnable with `npm run test -w @atlasterm/e2e -- --config=playwright.desktop.config.ts --project=desktop-accessibility` when the desktop dev server is already available.
- Desktop and Web E2E accept the in-progress Chinese default copy while staying compatible with current English prototypes.
- E2E includes explicit `zh-CN` default-path and `en-US` regional-path coverage for desktop and Web.
- E2E smoke-renders advertised market locales: `zh-CN`, `zh-TW`, `en-US`, `ja-JP`, `ko-KR`, `de-DE`, `fr-FR`, `es-ES`, `pt-BR`, `ru-RU`, `id-ID`, `vi-VN`, `th-TH`, `hi-IN`, and `ar-SA`.
- E2E runs the mobile companion at 320 px, verifies the offline sync preview fallback, checks dark OS status-surface colors, verifies live register/presence-push/pull success with bearer auth, checks repeated live refresh advances from the returned pull cursor, and sanity-checks Arabic launch without horizontal overflow.
- Fresh-port E2E runs are available with `npm run qa:e2e:fresh` so local QA can
  avoid stale Vite or static mobile web servers from reused ports.
- The full root `npm run qa` lane uses `npm run qa:e2e:fresh` for E2E so
  release-machine QA always starts Web, Desktop, mobile companion, and mock
  servers on freshly allocated local ports. `npm run qa:e2e` remains available
  for manual compatibility checks, but it is not the release gate.
- Web-only E2E is isolated with `npm run test:web -w @atlasterm/e2e` and
  `npm run test:web:fresh -w @atlasterm/e2e`, which start only the Web Admin
  app servers and admin snapshot mock.
- E2E Playwright configs, scripts, and specs are covered by `npm run typecheck:e2e`, which is included in root `npm run typecheck`.
- E2E strict i18n gate is runnable with `npm run test:i18n-strict -w @atlasterm/e2e`.
- Test reports are retained for failed CI runs.
- Native mobile device E2E strategy is documented, with an app-side preflight
  and locale-independent Maestro smoke flow ready before simulator/emulator
  execution joins CI.

## Release Gate

- Rust workspace formatting, clippy, and tests pass in an environment with Rust installed.
- RustSec advisory audit passes with `npm run qa:rust-advisory`; release and CI
  hosts must have `cargo-audit` installed before running the Public Beta gate.
- Tauri shell release build check passes with `npm run qa:tauri`.
- `apps/mobile` installs dependencies and passes TypeScript checks plus mobile sync client tests.
- Native mobile smoke preflight passes and statically verifies the no-endpoint
  offline fallback flow; strict simulator/emulator smoke requires Maestro plus
  iOS/Android device tooling on the host.
- `apps/web` installs dependencies, passes locale unit tests, typechecks, and builds.
- `tests/e2e` installs browsers and passes smoke tests.
- Root `npm run qa` includes lint, Sync API docs contract checks, handoff hygiene, desktop release packaging tests, desktop release evidence tests, Sync release package hygiene tests, TypeScript, unit tests, production builds, SRI verification, security-header checks, bundle-size checks, and E2E acceptance.
- CI Rust job runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
- Local release candidates pass `npm run qa:release`, which includes root QA, `npm run qa:i18n-release`, and the native mobile smoke preflight.
- Public Beta release candidates pass `npm run qa:release:public`, which adds Rust workspace gates, required Desktop real SSH smoke fixture validation, Tauri shell build check, high-severity audit, documented accepted moderate risk validation, Web Admin Lighthouse (`npm run qa:lighthouse`) with run warnings treated as release failures, Web Admin bundle token scanning, self-hosted Sync smoke, visual QA, and release metadata checks. Missing `JOESSH_REAL_SSH_*` fixture variables are a No-Go, not a skipped dogfood pass. Windows release machines may run `npm run qa:release:public:fixture` to start the local OpenSSH dogfood fixture, write Desktop real SSH smoke evidence, and then run the full public gate under that fixture environment.
- Public Beta release candidates include the real Web Admin + Sync browser smoke with `npm run qa:e2e:web-real-sync:fresh` before visual QA.
- CI must keep the public release gate wired: source prerelease contract tests, artifact checksum tests, desktop release packaging tests, desktop release evidence tests, Desktop real SSH smoke with `JOESSH_REAL_SSH_SMOKE=1`, Sync release package hygiene tests, Web Admin release package tests, Web Admin bundle token scan tests, SBOM verifier tests, release provenance tests, Lighthouse audit fail-closed tests, release draft dry-run fixture tests, publish preflight fixture tests, fresh visual QA, production audit with the dependency risk register, Tauri shell build, mobile native preflight, self-hosted Sync smoke, and `check-public-release-readiness` all run from GitHub Actions.
- `0.1.0-beta.20` and `0.1.0-beta.21` are permanently zero-upload-asset source
  prereleases. Beta.22 also has zero GitHub upload assets; its only binary route
  is the exact x64 MSIX submitted through Partner Center. The beta.23
  `1.1.23.0` qualification attempt is superseded and must not be submitted.
  The beta.24 `1.1.24.0` qualification attempt is also superseded and remains
  immutable. The beta.25 `1.1.25.0` strict qualification run returned the
  required WACK TEST 92 `DPIAwarenessValidation` warning; its exact package and
  evidence are immutable, superseded, and cannot be reused. Beta.26 preserves
  the zero-GitHub-assets boundary for its distinct MSIX `1.1.26.0` replacement
  candidate. The other binary package checks below are internal validation only
  for those source trees;
  full multi-platform binary publication requires a distinct unused
  `FULL_RELEASE_VERSION` after beta.26 and a fresh pass through the complete
  artifact gate.
- Release machines must run `npm run release:publish-preflight` after Desktop,
  Web Admin, Sync, and SBOM artifacts are generated; this command verifies the
  healthy Git checkout, clean working tree outside `reports/release/`, release
  tag pointing at `HEAD`, actual checksum manifests, Desktop signing/notarization evidence, SBOM
  coverage, release provenance, GitHub CLI availability/authentication, absence
  of an existing GitHub Release for the same tag, and GitHub Release draft
  dry-run before upload. The draft dry-run
  only uploads staged files from `reports/release/` and compares that upload set
  against all `SHA256SUMS.txt` entries, so every uploaded evidence or artifact
  file must be checksum-covered before release.
- Release machines generate provenance with `npm run release:provenance` after
  the annotated release tag exists, then verify it with
  `npm run release:provenance:verify`; the provenance file binds the release tag,
  commit, `git fsck --strict` result, release notes hash,
  lockfile hashes, toolchain versions, the fixed Public Beta checksum manifest
  set, and staged artifact hashes into
  `reports/release/release-provenance.json`.
- `npm run release:verify-checksums` recursively discovers every staged
  `reports/release/**/SHA256SUMS.txt` manifest so Desktop evidence, Sync smoke
  evidence, SBOM, Web Admin, and future release attachments cannot bypass hash
  verification by living outside the original fixed manifest list.
- Desktop release evidence verification recomputes each artifact hash from disk
  and requires the evidence artifact sha256 to match the manifest hash in
  `reports/release/desktop/SHA256SUMS.txt`; Windows/macOS signing or
  notarization text must also mention the artifact path, file name, or artifact
  sha256. It also requires
  `reports/release/desktop/release-evidence-SHA256SUMS.txt` to bind
  `release-evidence.json`.
- Web Admin public release packages are built with `npm run release:web`; the
  gate verifies the uploadable
  `reports/release/web/joessh-web-admin-<FULL_RELEASE_VERSION>.zip` artifact rather than
  checksum coverage for loose `dist` files. The package self-test also rejects
  `--output` or `--checksum` paths outside the repository root so release
  artifacts cannot be written outside the staged release tree by mistake.
- Web Admin staged release packages are verified with
  `node scripts/verify-web-release-package.mjs` during publish preflight; the
  verifier opens the zip, requires `_headers`, `.well-known/security.txt`,
  offline/404/manifest/Service Worker files plus JS/CSS assets, checks
  deployment security headers and manifest basics, and scans packaged text
  assets for token or high-entropy credential leaks.
- Public release SBOMs are generated with `npm run release:sbom`, verified with
  `npm run release:sbom:verify`, and checksum-covered by
  `reports/release/SBOM-SHA256SUMS.txt` before release draft creation; the
  Rust workspace and Tauri shell Cargo metadata must include both workspace
  packages and required third-party dependency packages. Only the canonical
  npm CycloneDX files are public; raw Cargo metadata stays under
  `reports/internal/release-inputs/`. Verification rejects random
  `serialNumber`, `metadata.timestamp`, checkout names, absolute paths,
  unstable key ordering, and non-LF public SBOM output.
  The checksum manifest exactly covers the Desktop/Web npm SBOMs and the
  sanitized `cargo-workspace-sbom.cdx.json` and
  `tauri-cargo-sbom.cdx.json`; it never covers raw Cargo metadata.
- Build-specific license QA runs `npm run qa:third-party-licenses` for
  fail-closed fixtures, then runs `npm run release:third-party-licenses` and
  `npm run release:third-party-licenses:verify` against the exact release
  dependency graph. The public outputs are the manifest, full notices text,
  and `THIRD-PARTY-LICENSES-SHA256SUMS.txt`. The manifest hash-binds root
  `LICENSE`, and the installed notices render that complete product MIT license
  before the dependency evidence.
- Desktop Tauri QA runs `npm run release:desktop:legal-resource` before build.
  The verified notice is bundled as `legal/THIRD-PARTY-NOTICES.txt`, and the
  Settings legal panel must load that installed resource rather than a static
  copy that can become stale.
- Strict release candidates pass `npm run qa:release:strict` on a host with Cargo, Maestro, Android, and iOS simulator/emulator tooling.
- Self-hosted Sync release candidates pass `npm run qa:sync:self-hosted-smoke` against a real local service with auth, CORS, device registration, and admin snapshot projection.
- Sync release package hygiene passes with `npm run qa:sync-release-package`,
  proving stale staged Sync binaries are removed, release evidence files are
  preserved, and `reports/release/sync/SHA256SUMS.txt` targets the current
  platform artifact.
- Packaged Sync release candidates pass `npm run qa:sync:release-smoke`, which
  builds `reports/release/sync/joessh-sync-<FULL_RELEASE_VERSION>-<platform>-<arch>`,
  verifies its checksum manifest, and runs the same local service smoke against
  the published binary.
- Packaged Sync backup/restore release candidates pass
  `npm run qa:sync:release-backup-restore-smoke`, which runs the restore drill
  against the staged release binary and records that binary's path, sha256, and
  checksum manifest in release evidence.
- Sync config guard release candidates pass
  `npm run qa:sync:config-guard-smoke`, which starts a real local service and
  verifies public binds without metrics auth or durable storage fail startup and
  a duplicate instance cannot acquire the same JSON ledger lock.
- Sync backup/restore release candidates pass
  `npm run qa:sync:backup-restore-smoke`, which restarts a real local service
  after restoring an operator backup over a corrupted JSON ledger and writes
  local drill evidence to `reports/smoke/sync/backup-restore-smoke.json` plus
  `reports/smoke/sync/backup-restore-smoke-SHA256SUMS.txt`.
- `npm run qa:i18n-release` passes before release candidates; incomplete locale packs are allowed only in developer builds.
- API docs match shipped request and response payloads; `npm run qa:sync-api-docs` passes.
- No production build ships with visible untranslated core navigation, command, team, billing, vault, SFTP, sync, or audit strings.
