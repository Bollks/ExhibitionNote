import { zodResolver } from "@hookform/resolvers/zod";
import { useState } from "react";
import { Controller, useForm, useWatch } from "react-hook-form";
import {
  confirmedExhibitionInputSchema,
  type ConfirmedExhibitionInput,
} from "../../../shared/contracts/exhibition";

interface ExhibitionFieldsFormProps {
  defaultValues: ConfirmedExhibitionInput;
  onSubmit: (value: ConfirmedExhibitionInput) => Promise<void>;
  submitLabel?: string;
}

const optionalFields = [
  ["venueName", "场馆或具体地点", 1_000],
  ["address", "详细地址（原文没有则留空）", 1_000],
  ["openingHoursText", "开放时间", 2_000],
  ["ticketPriceText", "票价", 2_000],
  ["sourceUrl", "来源链接", 2_048],
  ["notes", "备注", 5_000],
] as const;

export function ExhibitionFieldsForm({
  defaultValues,
  onSubmit,
  submitLabel = "确认保存",
}: ExhibitionFieldsFormProps) {
  const [saving, setSaving] = useState(false);
  const [submitError, setSubmitError] = useState<string>();
  const {
    control,
    register,
    handleSubmit,
    setValue,
    formState: { errors, isValid },
  } = useForm<ConfirmedExhibitionInput>({
    defaultValues,
    mode: "onChange",
    resolver: zodResolver(confirmedExhibitionInputSchema),
  });
  const dateKind = useWatch({ control, name: "dateKind" });
  const startDate = useWatch({ control, name: "startDate" });

  async function submit(value: ConfirmedExhibitionInput) {
    setSaving(true);
    setSubmitError(undefined);
    try {
      await onSubmit(value);
    } catch {
      setSubmitError("保存失败，请检查内容后重试。");
      setSaving(false);
    }
  }

  return (
    <form
      className="exhibition-form"
      noValidate
      onSubmit={handleSubmit(submit)}
    >
      <label>
        展览名称
        <input maxLength={500} {...register("name")} />
        {errors.name ? (
          <span className="field-error">请输入展览名称。</span>
        ) : null}
      </label>

      <label>
        展期类型
        <select
          {...register("dateKind", {
            onChange: (event) => {
              const kind = event.target
                .value as ConfirmedExhibitionInput["dateKind"];
              if (kind === "unknown") {
                setValue("startDate", null, { shouldValidate: true });
                setValue("endDateInclusive", null, { shouldValidate: true });
              }
              if (kind === "single_day") {
                const current = startDate ?? "";
                setValue("startDate", current || null, {
                  shouldValidate: true,
                });
                setValue("endDateInclusive", current || null, {
                  shouldValidate: true,
                });
              }
            },
          })}
        >
          <option value="unknown">日期待补充</option>
          <option value="single_day">单日展览</option>
          <option value="range">连续展期</option>
        </select>
      </label>

      {dateKind === "single_day" ? (
        <Controller
          control={control}
          name="startDate"
          render={({ field }) => (
            <label>
              展览日期
              <input
                type="date"
                value={field.value ?? ""}
                onChange={(event) => {
                  const value = event.target.value || null;
                  field.onChange(value);
                  setValue("endDateInclusive", value, { shouldValidate: true });
                }}
              />
            </label>
          )}
        />
      ) : null}

      {dateKind === "range" ? (
        <div className="date-fields">
          <Controller
            control={control}
            name="startDate"
            render={({ field }) => (
              <label>
                开始日期
                <input
                  type="date"
                  value={field.value ?? ""}
                  onChange={(event) =>
                    field.onChange(event.target.value || null)
                  }
                />
              </label>
            )}
          />
          <Controller
            control={control}
            name="endDateInclusive"
            render={({ field }) => (
              <label>
                结束日期（包含当天）
                <input
                  type="date"
                  value={field.value ?? ""}
                  onChange={(event) =>
                    field.onChange(event.target.value || null)
                  }
                />
              </label>
            )}
          />
        </div>
      ) : null}
      {errors.startDate || errors.endDateInclusive ? (
        <p className="field-error">请检查展览日期。</p>
      ) : null}

      <label>
        时区
        <input {...register("timeZone")} />
        {errors.timeZone ? (
          <span className="field-error">请输入有效时区。</span>
        ) : null}
      </label>

      {optionalFields.map(([name, label, maxLength]) => (
        <Controller
          control={control}
          key={name}
          name={name}
          render={({ field }) => (
            <label>
              {label}
              {name === "notes" ? (
                <textarea
                  maxLength={maxLength}
                  value={field.value ?? ""}
                  onChange={(event) =>
                    field.onChange(event.target.value || null)
                  }
                />
              ) : (
                <input
                  maxLength={maxLength}
                  type={name === "sourceUrl" ? "url" : "text"}
                  value={field.value ?? ""}
                  onChange={(event) =>
                    field.onChange(event.target.value || null)
                  }
                />
              )}
              {errors[name] ? (
                <span className="field-error">请检查此项内容。</span>
              ) : null}
            </label>
          )}
        />
      ))}

      <label>
        原始介绍文字
        <textarea rows={7} {...register("originalText")} />
        {errors.originalText ? (
          <span className="field-error">原始文字过长。</span>
        ) : null}
      </label>

      {submitError ? <p role="alert">{submitError}</p> : null}
      <button
        className="primary-button"
        disabled={!isValid || saving}
        type="submit"
      >
        {saving ? "正在保存…" : submitLabel}
      </button>
    </form>
  );
}
