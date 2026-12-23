import { Form } from "@raycast/api";
import { useState } from "react";
import { isoDate } from "./cli.ts";
import { dayInWords } from "./dates.ts";
import { EditText } from "./edit-text.tsx";
import { lifeos } from "./screen.tsx";

export default function Reflect() {
  const [date, setDate] = useState(() => new Date());
  const day = isoDate(date);

  return (
    <EditText
      screen="Reflect"
      field="Reflection"
      what={dayInWords(day)}
      textId={day}
      source={{
        read: () => lifeos.reflection(day),
        write: (text, version) => lifeos.reflect(day, text, version),
      }}
    >
      <Form.DatePicker
        id="day"
        title="Day"
        type={Form.DatePicker.Type.Date}
        max={new Date()}
        value={date}
        onChange={(picked) => picked && setDate(picked)}
      />
    </EditText>
  );
}
