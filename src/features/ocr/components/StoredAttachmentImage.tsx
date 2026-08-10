import { useEffect, useState } from "react";
import {
  readExhibitionAttachment,
  type ExhibitionAttachment,
} from "../api/imageDrafts";

export function StoredAttachmentImage({
  attachment,
}: {
  attachment: ExhibitionAttachment;
}) {
  const [url, setUrl] = useState<string>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let active = true;
    let objectUrl: string | undefined;
    void readExhibitionAttachment(attachment.id)
      .then((bytes) => {
        if (!active) return;
        const copy = Uint8Array.from(bytes).buffer;
        objectUrl = URL.createObjectURL(
          new Blob([copy], { type: attachment.mimeType }),
        );
        setUrl(objectUrl);
      })
      .catch(() => active && setFailed(true));
    return () => {
      active = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [attachment.id, attachment.mimeType]);
  if (failed) return <p role="alert">原始图片读取失败。</p>;
  if (!url) return <p role="status">正在读取原始图片…</p>;
  return <img alt="展览原始资料" className="stored-attachment" src={url} />;
}
