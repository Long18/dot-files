import codex from "@lobehub/icons-static-svg/icons/codex.svg?raw";
import {
  mdiChevronDown,
  mdiChevronRight,
  mdiChevronUp,
  mdiClose,
  mdiConsole,
  mdiFileCogOutline,
  mdiFolderOutline,
  mdiHomeOutline,
  mdiLinkVariant,
  mdiMicrosoftWindows,
  mdiPackageVariantClosed,
  mdiPowershell,
  mdiTune,
} from "@mdi/js";
import {
  siApple,
  siArchlinux,
  siBrave,
  siClaude,
  siCursor,
  siDebian,
  siDotnet,
  siFedora,
  siGit,
  siGooglechrome,
  siIntellijidea,
  siLinux,
  siNeovim,
  siSharex,
  siUbuntu,
  siUnity,
  siZsh,
} from "simple-icons";

// Ready-made icons from npm, all on the same 24 px grid. The build keeps only the ones named here.
const PATHS = {
  home: mdiHomeOutline,
  link: mdiLinkVariant,
  box: mdiPackageVariantClosed,
  sliders: mdiTune,
  close: mdiClose,
  up: mdiChevronUp,
  down: mdiChevronDown,
  right: mdiChevronRight,
  file: mdiFileCogOutline,
  folder: mdiFolderOutline,
  terminal: mdiConsole,
  macos: siApple.path,
  windows: mdiMicrosoftWindows,
  linux: siLinux.path,
  ubuntu: siUbuntu.path,
  debian: siDebian.path,
  arch: siArchlinux.path,
  fedora: siFedora.path,
  claude: siClaude.path,
  codex: / d="([^"]+)"/.exec(codex)?.[1] ?? "",
  cursor: siCursor.path,
  unity: siUnity.path,
  neovim: siNeovim.path,
  ideavim: siIntellijidea.path,
  zsh: siZsh.path,
  powershell: mdiPowershell,
  git: siGit.path,
  brave: siBrave.path,
  chrome: siGooglechrome.path,
  sharex: siSharex.path,
  dotnet: siDotnet.path,
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  return (
    <svg className="icon" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path d={PATHS[name]} fillRule="evenodd" />
    </svg>
  );
}
