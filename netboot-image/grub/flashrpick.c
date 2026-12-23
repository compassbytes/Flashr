/* flashrpick.c - hand the choice from the Flashr menu to iPXE.
 *
 * "flashrpick NAME" stores NAME in the EFI variable FlashrPick. The variable is
 * volatile: it lives in memory only and is gone after a restart.
 * iPXE reads it as ${efi/FlashrPick}.
 *
 * Copyright (C) 2026 Compassbytes
 * License: GNU GPL version 3 or later, like GRUB itself.
 */
#include <grub/dl.h>
#include <grub/efi/api.h>
#include <grub/efi/efi.h>
#include <grub/extcmd.h>
#include <grub/i18n.h>
#include <grub/misc.h>

GRUB_MOD_LICENSE ("GPLv3+");

static const grub_guid_t flashr_guid =
  { 0x3b1f6c52, 0x8d0e, 0x4c7a, { 0x9a, 0x41, 0x46, 0x6c, 0x61, 0x73, 0x68, 0x72 } };

static grub_err_t
grub_cmd_flashrpick (grub_command_t cmd __attribute__ ((unused)), int argc, char **args)
{
  if (argc != 1)
    return grub_error (GRUB_ERR_BAD_ARGUMENT, N_("one argument expected"));
  return grub_efi_set_variable_with_attributes ("FlashrPick", &flashr_guid, args[0],
						grub_strlen (args[0]), GRUB_EFI_VARIABLE_BOOTSERVICE_ACCESS);
}

static grub_command_t cmd;

GRUB_MOD_INIT (flashrpick)
{
  cmd = grub_register_command ("flashrpick", grub_cmd_flashrpick, N_("NAME"),
			       N_("Pass the chosen menu item to iPXE."));
}

GRUB_MOD_FINI (flashrpick)
{
  grub_unregister_command (cmd);
}
