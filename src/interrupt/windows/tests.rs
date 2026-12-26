use windows_sys::Win32::System::Console::CTRL_BREAK_EVENT;

use super::*;

/// One test for everything, because the handler can only write to global variables.
#[test]
fn remembers_what_was_pressed_unless_a_task_owns_the_console() {
    let interrupt = Interrupt(());
    let press = |event| assert_eq!(unsafe { remember(event) }, HANDLED);
    let owned_by_task = CtrlCForTask::start();
    press(CTRL_C_EVENT);
    assert_eq!(interrupt.received(), None);
    drop(owned_by_task);
    press(CTRL_C_EVENT);
    assert_eq!(interrupt.received(), Some(SIGINT));
    press(CTRL_BREAK_EVENT);
    assert_eq!(interrupt.received(), Some(SIGBREAK));
}
