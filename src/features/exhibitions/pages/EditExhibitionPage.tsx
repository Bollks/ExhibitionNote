import { useEffect, useState } from "react";
import { useNavigate, useParams } from "react-router";
import type { Exhibition } from "../../../shared/contracts/exhibition";
import { getExhibition, updateExhibition } from "../api/exhibitions";
import { ExhibitionFieldsForm } from "../components/ExhibitionFieldsForm";

export function EditExhibitionPage() {
  const { id } = useParams();
  const navigate = useNavigate();
  const [record, setRecord] = useState<Exhibition>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    if (!id) return;
    void getExhibition(id)
      .then(setRecord)
      .catch(() => setError("展览详情加载失败。"));
  }, [id]);
  if (error) return <p role="alert">{error}</p>;
  if (!record) return <p role="status">正在加载展览…</p>;
  const recordId = record.id;
  const revision = record.revision;
  const fields = {
    name: record.name,
    dateKind: record.dateKind,
    startDate: record.startDate,
    endDateInclusive: record.endDateInclusive,
    timeZone: record.timeZone,
    venueName: record.venueName,
    address: record.address,
    openingHoursText: record.openingHoursText,
    ticketPriceText: record.ticketPriceText,
    originalText: record.originalText,
    sourceUrl: record.sourceUrl,
    notes: record.notes,
  };
  return (
    <section className="content-panel">
      <div className="page-heading">
        <p className="eyebrow">修改记录</p>
        <h1>编辑展览</h1>
      </div>
      <ExhibitionFieldsForm
        defaultValues={fields}
        submitLabel="保存修改"
        onSubmit={async (exhibition) => {
          try {
            const saved = await updateExhibition({
              id: recordId,
              expectedRevision: revision,
              exhibition,
            });
            navigate(`/exhibitions/${saved.id}`);
          } catch (caught) {
            if (
              typeof caught === "object" &&
              caught &&
              "code" in caught &&
              caught.code === "revision_conflict"
            ) {
              setError("这条记录已被更新，请重新载入后再试。");
              throw caught;
            }
            throw caught;
          }
        }}
      />
    </section>
  );
}
