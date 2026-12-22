# 2. A state machine at the centre

**Status:** accepted

**Context.** Browser features interact: closing a tab touches the split it was in, the space, the
archive, the live page and the focus. Spread over callbacks, this becomes untestable.

**Decision.** `application::Core` is a state machine. Events go in; a new state and a list of
effects come out. Results of effects come back as events. Ports are only used by the runtime.

**Consequences.**
- Behaviour is tested by feeding events and reading state, without mocks.
- Views are functions of the state; there is no second copy to keep in sync.
- Asynchronous answers must be correlated by identifiers and may arrive after their subject is
  gone: handlers ignore unknown ids.
