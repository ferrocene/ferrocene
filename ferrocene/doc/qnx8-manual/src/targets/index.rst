.. SPDX-License-Identifier: MIT OR Apache-2.0
   SPDX-FileCopyrightText: The Ferrocene Developers

Compilation targets overview
============================

Ferrocene has support for multiple compilation targets and host platforms.
.. Targets are categorized into :doc:`levels of support <user-manual:targets/index>`.

This page lists the current support status for QNX 8 targets, and individual
pages with more details are provided for QNX 8 Qualified targets.

.. _qualified-targets:

Qualified QNX 8 targets
-----------------------


.. list-table::
   :header-rows: 1

   * - Target
     - Tuple
     - Kind
     - Standard library
     - Notes

   * - :ref:`aarch64-certified-qnx`
     - ``aarch64-certified-qnx``
     - Cross-compilation
     - Full
     - Only qualified when cross-compiled from :ref:`x86_64-unknown-linux-gnu`.

   * - :ref:`x86_64-pc.certified-qnx`
     - ``x86_64-pc.certified-qnx``
     - Cross-compilation
     - Full
     - Only qualified when cross-compiled from :ref:`x86_64-unknown-linux-gnu`.

Supported QNX 8 targets
-----------------------


.. list-table::
   :header-rows: 1

   * - Target
     - Tuple
     - Kind
     - Standard library
     - Notes

   * - :ref:`aarch64-unknown-qnx`
     - ``aarch64-unknown-qnx``
     - Cross-compilation
     - Full
     - Only supported when cross-compiled from :ref:`x86_64-unknown-linux-gnu`.

   * - :ref:`x86_64-pc-qnx`
     - ``x86_64-pc-qnx``
     - Cross-compilation
     - Full
     - Only supported when cross-compiled from :ref:`x86_64-unknown-linux-gnu`.


Unsupported targets
-------------------

The Rust compiler includes support for additional targets that are not yet
included in Ferrocene. If you need support for them please reach out to the
Ferrocene support team.
