/** On a ground of its own, so the page under it can neither cover it nor lose it in its colours. */
const WhoseView = ({ said }: { readonly said: string }) => (
  <span
    data-view-by
    className="pointer-events-none min-w-0 truncate rounded-md bg-bg px-1.5 py-px text-[11.5px] text-faint"
  >
    {said}
  </span>
);

export default WhoseView;
