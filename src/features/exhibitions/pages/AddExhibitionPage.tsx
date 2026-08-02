import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router";
import type { ConfirmedExhibitionInput } from "../../../shared/contracts/exhibition";
import { getAppSettings } from "../../settings/api/settings";
import { createConfirmedExhibition } from "../api/exhibitions";
import { ExhibitionFieldsForm } from "../components/ExhibitionFieldsForm";
import { emptyExhibitionInput } from "../model/defaultExhibition";

export function AddExhibitionPage() {
  const navigate = useNavigate();
  const submitting = useRef(false);
  const [defaults, setDefaults] = useState<ConfirmedExhibitionInput>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    void getAppSettings()
      .then((settings) =>
        setDefaults(emptyExhibitionInput(settings.defaultTimeZone)),
      )
      .catch(() => setError("无法读取默认设置。"));
  }, []);

  if (error) return <p role="alert">{error}</p>;
  if (!defaults) return <p role="status">正在准备表单…</p>;
  return (
    <section className="content-panel">
      <div className="page-heading">
        <div>
          <p className="eyebrow">手动录入</p>
          <h1>添加展览</h1>
        </div>
        <p>填写后需要点击“确认保存”，此前不会写入正式数据。</p>
      </div>
      <ExhibitionFieldsForm
        defaultValues={defaults}
        onSubmit={async (exhibition) => {
          if (submitting.current) return;
          submitting.current = true;
          try {
            const created = await createConfirmedExhibition({
              exhibition,
              provenance: { kind: "manual" },
              sourceImageDraftIds: [],
            });
            navigate(`/exhibitions/${created.id}`);
          } catch (error) {
            submitting.current = false;
            throw error;
          }
        }}
      />
    </section>
  );
}
