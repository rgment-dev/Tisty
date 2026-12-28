import { render } from "@testing-library/react";
import { asksSure } from "../sure";
import Sure from "../ui/Sure";

export const asksOnScreen = () =>
  asksSure(
    (said, buttons) =>
      new Promise((done) => {
        const { unmount } = render(
          <Sure
            said={said}
            buttons={buttons}
            onAnswer={(yes) => {
              unmount();
              done(yes);
            }}
          />,
        );
      }),
  );
