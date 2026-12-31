macro_rules! left_whole {
    () => {
        "in one `task_edit_steps` (`action: \"tick\"` or `\"set_state\"`): the steps you finished, \
         if any, and `state` with what is done, what is left and the decisions in force. If \
         another session leads that task (it gave you the step), leave instead a `task_note` with `step`, and \
         your records on it: ticks, the state and saying it done are the lead's."
    };
}
