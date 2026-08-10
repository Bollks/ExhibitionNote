import { useEffect, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import type { Exhibition } from "../../../shared/contracts/exhibition";
import {
  deleteExhibition,
  getExhibition,
  setExhibitionArchived,
  setExhibitionLifecycle,
} from "../api/exhibitions";
import { ExhibitionStatusBadge } from "../components/ExhibitionStatusBadge";
import { ocrRuntime } from "../../../config/features";
import {
  listExhibitionSourceImages,
  type ExhibitionAttachment,
} from "../../ocr/api/imageDrafts";
import { StoredAttachmentImage } from "../../ocr/components/StoredAttachmentImage";

function errorMessage(error: unknown): string {
  if (
    typeof error === "object" &&
    error &&
    "code" in error &&
    error.code === "revision_conflict"
  ) {
    return "这条记录已被更新，请重新载入后再试。";
  }
  return "操作失败，请稍后重试。";
}

export function ExhibitionDetailPage() {
  const { id } = useParams();
  const navigate = useNavigate();
  const [exhibition, setExhibition] = useState<Exhibition>();
  const [error, setError] = useState<string>();
  const [attachments, setAttachments] = useState<ExhibitionAttachment[]>([]);
  useEffect(() => {
    if (!id) return;
    let active = true;
    void getExhibition(id)
      .then((value) => {
        if (active) setExhibition(value);
      })
      .catch(() => {
        if (active) setError("展览详情加载失败。");
      });
    return () => {
      active = false;
    };
  }, [id]);
  useEffect(() => {
    if (!id || !ocrRuntime.enabled) return;
    void listExhibitionSourceImages(id)
      .then(setAttachments)
      .catch(() => undefined);
  }, [id]);

  async function act(action: () => Promise<Exhibition>) {
    try {
      setExhibition(await action());
      setError(undefined);
    } catch (caught) {
      setError(errorMessage(caught));
    }
  }

  if (error && !exhibition) return <p role="alert">{error}</p>;
  if (!exhibition) return <p role="status">正在加载展览…</p>;
  return (
    <article className="content-panel detail-panel">
      <div className="page-heading page-heading-row">
        <div>
          <p className="eyebrow">展览详情</p>
          <h1>
            {exhibition.lifecycleStatus === "cancelled" ? "[已取消] " : ""}
            {exhibition.name}
          </h1>
        </div>
        <ExhibitionStatusBadge exhibition={exhibition} />
      </div>
      {error ? <p role="alert">{error}</p> : null}
      <dl className="detail-grid">
        <div>
          <dt>展期</dt>
          <dd>
            {exhibition.dateKind === "unknown"
              ? "待补充"
              : exhibition.dateKind === "single_day"
                ? exhibition.startDate
                : `${exhibition.startDate} 至 ${exhibition.endDateInclusive}`}
          </dd>
        </div>
        <div>
          <dt>场馆</dt>
          <dd>{exhibition.venueName ?? "待补充"}</dd>
        </div>
        <div>
          <dt>地址</dt>
          <dd>{exhibition.address ?? "待补充"}</dd>
        </div>
        <div>
          <dt>开放时间</dt>
          <dd>{exhibition.openingHoursText ?? "待补充"}</dd>
        </div>
        <div>
          <dt>票价</dt>
          <dd>{exhibition.ticketPriceText ?? "待补充"}</dd>
        </div>
        <div>
          <dt>时区</dt>
          <dd>{exhibition.timeZone}</dd>
        </div>
      </dl>
      {exhibition.notes ? (
        <section>
          <h2>备注</h2>
          <p className="preserve-lines">{exhibition.notes}</p>
        </section>
      ) : null}
      {attachments.length ? (
        <section>
          <h2>原始图片</h2>
          <div className="stored-attachment-grid">
            {attachments.map((attachment) => (
              <StoredAttachmentImage
                attachment={attachment}
                key={attachment.id}
              />
            ))}
          </div>
        </section>
      ) : null}
      <div className="action-row">
        <Link
          className="secondary-button link-button"
          to={`/exhibitions/${exhibition.id}/edit`}
        >
          编辑
        </Link>
        <button
          type="button"
          onClick={() => {
            if (window.confirm("确认修改展览状态？"))
              void act(() =>
                setExhibitionLifecycle({
                  id: exhibition.id,
                  expectedRevision: exhibition.revision,
                  lifecycleStatus:
                    exhibition.lifecycleStatus === "active"
                      ? "cancelled"
                      : "active",
                }),
              );
          }}
        >
          {exhibition.lifecycleStatus === "active"
            ? "标记为已取消"
            : "恢复为进行中"}
        </button>
        <button
          type="button"
          onClick={() => {
            if (window.confirm("确认修改归档状态？"))
              void act(() =>
                setExhibitionArchived({
                  id: exhibition.id,
                  expectedRevision: exhibition.revision,
                  archived: exhibition.archivedAtMs === null,
                }),
              );
          }}
        >
          {exhibition.archivedAtMs === null ? "归档" : "取消归档"}
        </button>
        <button
          className="danger-button"
          type="button"
          onClick={() => {
            if (!window.confirm("确认永久删除这条展览记录？")) return;
            void deleteExhibition({
              id: exhibition.id,
              expectedRevision: exhibition.revision,
            })
              .then((result) =>
                navigate("/exhibitions", {
                  state: { cleanupWarning: result.cleanupWarningCount > 0 },
                }),
              )
              .catch((caught) => setError(errorMessage(caught)));
          }}
        >
          删除
        </button>
      </div>
    </article>
  );
}
