// Static sample conversation used on the login hero and the create-bot preview.
const MSGS: { me: boolean; text: string }[] = [
  { me: false, text: "Bhaiya 2 kg atta aur 1 chai bhej do" },
  { me: true, text: "2 kg atta + 1 chai, total ₹310. Confirm kar dun?" },
  { me: false, text: "Haan, confirm" },
  { me: true, text: "Ho gaya. Order #1042 pakka." },
];

export function ChatPreview() {
  return (
    <div aria-hidden="true" className="flex flex-col gap-2">
      {MSGS.map((m, i) => (
        <span key={i} className={m.me ? "bubble bubble-me" : "bubble bubble-cu"}>
          {m.text}
        </span>
      ))}
    </div>
  );
}
