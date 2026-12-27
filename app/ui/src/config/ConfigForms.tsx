import { type ComponentType, useContext } from "react";
import type { ConfigFormsProps } from "./ConfigFormsSlot";
import { EnvForm } from "./forms/EnvForm";
import { BackupsForm, DeleteForm, NewForm } from "./forms/FileForms";
import { PermissionsForm } from "./forms/PermissionsForm";
import { type BodyProps, SettingsForm } from "./forms/SettingsForm";
import { ModelForm, OutputStyleForm, StatusLineForm } from "./forms/ValueForms";
import type { FormKind } from "./types";
import { OpenItem } from "./view/openItem";

const BODIES: Record<FormKind, ComponentType<BodyProps>> = {
  permissions: PermissionsForm,
  environment: EnvForm,
  model: ModelForm,
  statusLine: StatusLineForm,
  outputStyle: OutputStyleForm,
};

export function ConfigForms({ form, overview, onDone }: ConfigFormsProps) {
  const openItem = useContext(OpenItem);
  const done = (saved: boolean, itemId?: string) => {
    if (saved && itemId !== undefined && form.kind === "new") openItem(itemId);
    onDone(saved);
  };
  const common = { overview, onDone: done };
  switch (form.kind) {
    case "new":
      return <NewForm {...common} target={form.target} itemKind={form.itemKind} />;
    case "delete":
      return <DeleteForm {...common} itemId={form.itemId} />;
    case "backups":
      return <BackupsForm {...common} itemId={form.itemId} />;
    default:
      return (
        <SettingsForm key={form.kind} {...common} target={form.target} Body={BODIES[form.kind]} />
      );
  }
}
